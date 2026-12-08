//! A thread da rede. Recebe pedidos (`Job`) por um canal, faz o trabalho
//! bloqueante (IMAP, SMTP, chaveiro) e devolve o resultado (`Done`) pela
//! função que a ponte passa, que leva tudo de volta à thread da tela.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Sender};

use crate::account::Account;
use crate::address::Address;
use crate::cache::FolderUpdate;
use crate::draft::Draft;
use crate::files::file_name;
use crate::folders::Folder;
use crate::net::{self, NetError, Session};
use crate::outgoing::{OutgoingFile, build_outgoing};
use crate::secrets::{self, Vault};

pub enum Job {
    /// Pastas a sincronizar, cada uma com os UIDs que o cache já tem.
    Sync {
        account: Account,
        folders: Vec<(String, HashSet<u32>)>,
        list_folders: bool,
    },
    SetFlag {
        account: Account,
        folder: String,
        uids: Vec<u32>,
        flag: &'static str,
        value: bool,
    },
    Delete {
        account: Account,
        folder: String,
        uids: Vec<u32>,
        trash: Option<String>,
    },
    Send {
        account: Account,
        draft: Draft,
        sent_folder: Option<String>,
    },
    /// Conta nova: entra no IMAP e, se der certo, guarda a senha.
    Verify {
        account: Account,
        password: String,
    },
    Forget {
        account_id: String,
    },
}

pub enum Done {
    /// Deu certo e não há nada a mostrar.
    Idle,
    Synced {
        account_id: String,
        folders: Option<Vec<Folder>>,
        updates: Vec<(String, FolderUpdate)>,
    },
    SyncFailed {
        message: &'static str,
    },
    Sent,
    SendFailed(String),
    Verified {
        account: Account,
        vault: Vault,
    },
    VerifyFailed(&'static str),
    ActionFailed(&'static str),
}

const NO_PASSWORD: &str = "A senha desta conta não foi encontrada. Remova a conta e adicione de novo.";
const ATTACHMENT_FAILED: &str = "Não foi possível ler o anexo";

/// Começa a thread e devolve o canal dos pedidos.
pub fn spawn(on_done: impl Fn(Done) + Send + 'static) -> Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::spawn(move || {
        let mut worker = Worker::default();
        for job in rx {
            on_done(worker.run(job));
        }
    });
    tx
}

#[derive(Default)]
struct Worker {
    /// Senhas já lidas do chaveiro.
    passwords: HashMap<String, String>,
}

impl Worker {
    fn run(&mut self, job: Job) -> Done {
        match job {
            Job::Sync { account, folders, list_folders } => self.sync(&account, folders, list_folders),
            Job::SetFlag { account, folder, uids, flag, value } => {
                self.act(&account, |s| net::set_flag(s, &folder, &uids, flag, value))
            }
            Job::Delete { account, folder, uids, trash } => {
                self.act(&account, |s| net::delete_messages(s, &folder, &uids, trash.as_deref()))
            }
            Job::Send { account, draft, sent_folder } => self.send(&account, &draft, sent_folder.as_deref()),
            Job::Verify { account, password } => self.verify(account, password),
            Job::Forget { account_id } => {
                self.passwords.remove(&account_id);
                secrets::delete_password(&account_id);
                Done::Idle
            }
        }
    }

    fn password(&mut self, account: &Account) -> Option<String> {
        if let Some(known) = self.passwords.get(&account.id) {
            return Some(known.clone());
        }
        let loaded = secrets::load_password(&account.id)?;
        self.passwords.insert(account.id.clone(), loaded.clone());
        Some(loaded)
    }

    fn open(&mut self, account: &Account) -> Result<Session, &'static str> {
        let password = self.password(account).ok_or(NO_PASSWORD)?;
        net::login(account, &password).map_err(|e| e.message())
    }

    fn sync(&mut self, account: &Account, folders: Vec<(String, HashSet<u32>)>, list_folders: bool) -> Done {
        let account_id = account.id.clone();
        let result = self.open(account).and_then(|mut session| {
            let listed = list_folders.then(|| net::list_folders(&mut session)).transpose().map_err(|e| e.message());
            let updates: Result<Vec<(String, FolderUpdate)>, &'static str> = folders
                .into_iter()
                .map(|(folder, known)| {
                    net::sync_folder(&mut session, &folder, &known).map(|u| (folder, u)).map_err(|e| e.message())
                })
                .collect();
            net::logout(session);
            Ok((listed?, updates?))
        });
        match result {
            Ok((folders, updates)) => Done::Synced { account_id, folders, updates },
            Err(message) => Done::SyncFailed { message },
        }
    }

    fn act(&mut self, account: &Account, action: impl FnOnce(&mut Session) -> Result<(), NetError>) -> Done {
        let result = self.open(account).and_then(|mut session| {
            let done = action(&mut session).map_err(|e| e.message());
            net::logout(session);
            done
        });
        match result {
            Ok(()) => Done::Idle,
            Err(message) => Done::ActionFailed(message),
        }
    }

    fn send(&mut self, account: &Account, draft: &Draft, sent_folder: Option<&str>) -> Done {
        let Some(password) = self.password(account) else { return Done::SendFailed(NO_PASSWORD.to_string()) };
        let files = match read_files(&draft.attachments) {
            Ok(files) => files,
            Err(name) => return Done::SendFailed(format!("{ATTACHMENT_FAILED} {name}.")),
        };
        let from = Address::new(&account.display_name, &account.address);
        let message = match build_outgoing(draft, &from, files) {
            Ok(message) => message,
            Err(e) => return Done::SendFailed(e.message()),
        };
        if let Err(e) = net::send_smtp(account, &password, &message) {
            return Done::SendFailed(e.message().to_string());
        }
        // Falhar ao guardar a cópia não desfaz o envio: só fica no log.
        let saved = sent_folder.map(|folder| self.act(account, |s| net::append_sent(s, folder, &message.formatted())));
        if let Some(Done::ActionFailed(message)) = saved {
            eprintln!("mosaic-mail: cópia nos enviados: {message}");
        }
        Done::Sent
    }

    fn verify(&mut self, account: Account, password: String) -> Done {
        match net::login(&account, &password) {
            Ok(session) => net::logout(session),
            Err(e) => return Done::VerifyFailed(e.message()),
        }
        let label = format!("Email: {}", account.address);
        match secrets::save_password(&account.id, &label, &password) {
            Ok(vault) => {
                self.passwords.insert(account.id.clone(), password);
                Done::Verified { account, vault }
            }
            Err(e) => {
                eprintln!("mosaic-mail: senha: {e}");
                Done::VerifyFailed("Não foi possível guardar a senha.")
            }
        }
    }
}

/// Lê os anexos; `Err` traz o nome do que falhou.
fn read_files(paths: &[String]) -> Result<Vec<OutgoingFile>, String> {
    paths
        .iter()
        .map(|path| {
            std::fs::read(path).map(|bytes| OutgoingFile { name: file_name(path), bytes }).map_err(|_| file_name(path))
        })
        .collect()
}
