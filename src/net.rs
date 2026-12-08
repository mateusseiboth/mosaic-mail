//! Rede: IMAP (crate `imap` sobre rustls, TLS desde o início) para listar
//! pastas, sincronizar, marcar, excluir e guardar nos enviados; SMTP
//! (lettre) para enviar. Tudo bloqueante: roda na thread do worker.

use std::collections::HashSet;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use imap::types::Flag;
use imap_proto::NameAttribute;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{SmtpTransport, Transport};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::account::Account;
use crate::cache::{FlagState, FolderUpdate};
use crate::discovery::{Security, Server};
use crate::folders::{Folder, build_folder, sort_folders};
use crate::message::{Message, parse_message};

type Tls = StreamOwned<ClientConnection, TcpStream>;
pub type Session = imap::Session<Tls>;

const TIMEOUT: Duration = Duration::from_secs(30);
/// Quantas mensagens recentes cada sincronização olha.
const WINDOW: u32 = 50;
/// Quanto de cada mensagem é baixado (anexos grandes ficam de fora).
const BODY_LIMIT: u32 = 262_144;
/// Pastas que ganham a contagem de não lidas.
const MAX_STATUS: usize = 30;

/// O que deu errado, para a tela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    Connect,
    Login,
    /// O SMTP recusou a mensagem (destinatário, autenticação).
    Rejected,
    Server(String),
}

impl NetError {
    pub fn message(&self) -> &'static str {
        match self {
            NetError::Connect => "Não foi possível conectar ao servidor. Verifique a conexão e tente de novo.",
            NetError::Login => "Não foi possível entrar. Confira o email e a senha.",
            NetError::Rejected => "O servidor recusou a mensagem. Confira os destinatários e a senha da conta.",
            NetError::Server(_) => "O servidor recusou o pedido. Tente de novo mais tarde.",
        }
    }
}

fn server_error(error: impl std::fmt::Display) -> NetError {
    NetError::Server(error.to_string())
}

// O provedor `ring` está marcado como obsoleto (sem algoritmos pós-quânticos),
// mas o `aws-lc-rs` exige cmake e um build C pesado; para IMAP basta o ring.
#[allow(deprecated)]
fn tls_config() -> Arc<ClientConfig> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let config = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .expect("TLS 1.2 e 1.3")
                .with_root_certificates(roots)
                .with_no_client_auth();
            Arc::new(config)
        })
        .clone()
}

fn connect_tcp(server: &Server) -> Result<TcpStream, NetError> {
    let addresses = (server.host.as_str(), server.port).to_socket_addrs().map_err(|_| NetError::Connect)?;
    let tcp =
        addresses.into_iter().find_map(|a| TcpStream::connect_timeout(&a, TIMEOUT).ok()).ok_or(NetError::Connect)?;
    tcp.set_read_timeout(Some(TIMEOUT)).map_err(|_| NetError::Connect)?;
    tcp.set_write_timeout(Some(TIMEOUT)).map_err(|_| NetError::Connect)?;
    Ok(tcp)
}

fn connect_tls(server: &Server) -> Result<Tls, NetError> {
    let name = ServerName::try_from(server.host.clone()).map_err(|_| NetError::Connect)?;
    let connection = ClientConnection::new(tls_config(), name).map_err(|_| NetError::Connect)?;
    Ok(StreamOwned::new(connection, connect_tcp(server)?))
}

/// Conecta e entra no IMAP da conta.
pub fn login(account: &Account, password: &str) -> Result<Session, NetError> {
    let mut client = imap::Client::new(connect_tls(&account.imap)?);
    client.read_greeting().map_err(|_| NetError::Connect)?;
    client.login(&account.username, password).map_err(|(e, _)| {
        eprintln!("mosaic-mail: login IMAP: {e}");
        NetError::Login
    })
}

fn attribute_text(attribute: &NameAttribute) -> String {
    match attribute {
        NameAttribute::NoSelect => "\\Noselect".to_string(),
        NameAttribute::All => "\\All".to_string(),
        NameAttribute::Archive => "\\Archive".to_string(),
        NameAttribute::Drafts => "\\Drafts".to_string(),
        NameAttribute::Flagged => "\\Flagged".to_string(),
        NameAttribute::Junk => "\\Junk".to_string(),
        NameAttribute::Sent => "\\Sent".to_string(),
        NameAttribute::Trash => "\\Trash".to_string(),
        NameAttribute::Extension(text) => text.to_string(),
        _ => String::new(),
    }
}

/// As pastas que dá para abrir, com as não lidas das primeiras.
pub fn list_folders(session: &mut Session) -> Result<Vec<Folder>, NetError> {
    let names = session.list(Some(""), Some("*")).map_err(server_error)?;
    let mut folders: Vec<Folder> = names
        .iter()
        .filter(|n| !n.attributes().contains(&NameAttribute::NoSelect))
        .map(|n| {
            let attributes: Vec<String> = n.attributes().iter().map(attribute_text).collect();
            build_folder(n.name(), n.delimiter(), &attributes)
        })
        .collect();
    sort_folders(&mut folders);
    for folder in folders.iter_mut().take(MAX_STATUS) {
        let status = session.status(&folder.name, "(UNSEEN)");
        folder.unread = status.ok().and_then(|s| s.unseen).unwrap_or(0);
    }
    Ok(folders)
}

fn read_flags(flags: &[Flag]) -> (bool, bool) {
    (flags.contains(&Flag::Seen), flags.contains(&Flag::Flagged))
}

fn join_uids(uids: &[u32]) -> String {
    uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}

/// As últimas mensagens da pasta: marcas de todas e o conteúdo das que o
/// cache não tem.
pub fn sync_folder(session: &mut Session, folder: &str, known: &HashSet<u32>) -> Result<FolderUpdate, NetError> {
    let mailbox = session.examine(folder).map_err(server_error)?;
    let uid_validity = mailbox.uid_validity.unwrap_or(0);
    if mailbox.exists == 0 {
        return Ok(FolderUpdate { uid_validity, window_start: 1, ..FolderUpdate::default() });
    }
    let start = mailbox.exists.saturating_sub(WINDOW - 1).max(1);
    let fetches = session.fetch(format!("{start}:*"), "(UID FLAGS)").map_err(server_error)?;
    let flags: Vec<FlagState> = fetches
        .iter()
        .filter_map(|f| {
            let (seen, flagged) = read_flags(f.flags());
            f.uid.map(|uid| FlagState { uid, seen, flagged })
        })
        .collect();
    let present: Vec<u32> = flags.iter().map(|f| f.uid).collect();
    let missing: Vec<u32> = present.iter().copied().filter(|uid| !known.contains(uid)).collect();
    let fetched = fetch_messages(session, &missing)?;
    let window_start = present.iter().copied().min().unwrap_or(1);
    Ok(FolderUpdate { uid_validity, fetched, flags, present, window_start })
}

fn fetch_messages(session: &mut Session, uids: &[u32]) -> Result<Vec<Message>, NetError> {
    if uids.is_empty() {
        return Ok(Vec::new());
    }
    let query = format!("(UID FLAGS BODY.PEEK[]<0.{BODY_LIMIT}>)");
    let fetches = session.uid_fetch(join_uids(uids), query).map_err(server_error)?;
    let messages = fetches
        .iter()
        .filter_map(|f| {
            let mut message = parse_message(f.body()?)?;
            let (seen, flagged) = read_flags(f.flags());
            message.uid = f.uid?;
            message.seen = seen;
            message.flagged = flagged;
            Some(message)
        })
        .collect();
    Ok(messages)
}

/// Liga ou desliga uma marca (`\\Seen`, `\\Flagged`).
pub fn set_flag(session: &mut Session, folder: &str, uids: &[u32], flag: &str, value: bool) -> Result<(), NetError> {
    session.select(folder).map_err(server_error)?;
    let sign = if value { "+" } else { "-" };
    session.uid_store(join_uids(uids), format!("{sign}FLAGS.SILENT ({flag})")).map_err(server_error)?;
    Ok(())
}

/// Move para os excluídos (ou apaga de vez quando já está lá ou não há
/// pasta de excluídos).
pub fn delete_messages(session: &mut Session, folder: &str, uids: &[u32], trash: Option<&str>) -> Result<(), NetError> {
    session.select(folder).map_err(server_error)?;
    let set = join_uids(uids);
    let target = trash.filter(|t| *t != folder);
    if let Some(trash) = target {
        if session.uid_mv(&set, trash).is_ok() {
            return Ok(());
        }
        session.uid_copy(&set, trash).map_err(server_error)?;
    }
    session.uid_store(&set, "+FLAGS.SILENT (\\Deleted)").map_err(server_error)?;
    session.expunge().map_err(server_error)?;
    Ok(())
}

/// Guarda uma cópia do que foi enviado.
pub fn append_sent(session: &mut Session, folder: &str, raw: &[u8]) -> Result<(), NetError> {
    session.append(folder, raw).flag(Flag::Seen).finish().map_err(server_error)?;
    Ok(())
}

pub fn logout(mut session: Session) {
    let _ = session.logout();
}

/// Envia pelo SMTP da conta.
pub fn send_smtp(account: &Account, password: &str, message: &lettre::Message) -> Result<(), NetError> {
    let server = &account.smtp;
    let builder = match server.security {
        Security::Tls => SmtpTransport::relay(&server.host),
        Security::StartTls => SmtpTransport::starttls_relay(&server.host),
    }
    .map_err(|_| NetError::Connect)?;
    let transport = builder
        .port(server.port)
        .credentials(Credentials::new(account.username.clone(), password.to_string()))
        .timeout(Some(TIMEOUT))
        .build();
    transport.send(message).map(|_| ()).map_err(|e| {
        eprintln!("mosaic-mail: SMTP: {e}");
        match e.is_permanent() {
            true => NetError::Rejected,
            false => NetError::Connect,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Precisa de rede: conecta no IMAP do Gmail com TLS e lê a saudação,
    /// sem login. Roda com `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn tls_greeting_from_a_public_server() {
        let server = Server { host: "imap.gmail.com".into(), port: 993, security: Security::Tls };
        let mut client = imap::Client::new(connect_tls(&server).expect("TLS"));
        let greeting = client.read_greeting().expect("saudação");
        assert!(String::from_utf8_lossy(&greeting).contains("OK"));
    }
}
