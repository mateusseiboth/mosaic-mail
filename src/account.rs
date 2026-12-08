//! Contas: o arquivo ~/.local/share/mosaic/mail/accounts.json e o
//! formulário de "adicionar conta" (servidores descobertos pelo domínio ou
//! digitados na configuração avançada). A senha não fica aqui (secrets.rs).

use serde::{Deserialize, Serialize};

use crate::address::is_valid_address;
use crate::discovery::{Security, Server, ServerConfig, discover};

const VERSION: u32 = 1;

pub const DEFAULT_SIGNATURE: &str = "Enviado do meu celular";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    /// O endereço em minúsculas.
    pub id: String,
    /// O nome da conta no título ("pessoal", "trabalho"...). Começa com o endereço.
    pub name: String,
    pub address: String,
    /// "Seu nome": vai no remetente das mensagens.
    pub display_name: String,
    /// Usuário do login; quase sempre o endereço.
    pub username: String,
    pub imap: Server,
    pub smtp: Server,
    pub signature: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct AccountBook {
    version: u32,
    accounts: Vec<Account>,
}

pub fn serialize_accounts(accounts: &[Account]) -> String {
    let book = AccountBook { version: VERSION, accounts: accounts.to_vec() };
    serde_json::to_string_pretty(&book).unwrap_or_default()
}

/// `None` se o arquivo for de outra versão ou não der para ler.
pub fn parse_accounts(text: &str) -> Option<Vec<Account>> {
    serde_json::from_str::<AccountBook>(text).ok().filter(|b| b.version == VERSION).map(|b| b.accounts)
}

/// O formulário de "adicionar conta", como a tela manda.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct AccountForm {
    pub address: String,
    pub display_name: String,
    pub advanced: bool,
    pub username: String,
    pub imap_host: String,
    pub imap_port: String,
    pub smtp_host: String,
    pub smtp_port: String,
    pub smtp_security: String,
}

/// Por que o formulário não vale. As mensagens vão para a tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormError {
    InvalidAddress,
    UnknownProvider,
    MissingServer,
    InvalidPort,
    Duplicate,
}

impl FormError {
    pub fn message(self) -> &'static str {
        match self {
            FormError::InvalidAddress => "Digite um endereço de email válido.",
            FormError::UnknownProvider => {
                "Não encontramos as configurações desta conta. Toque em configuração avançada."
            }
            FormError::MissingServer => "Informe os servidores de entrada e de saída.",
            FormError::InvalidPort => "Informe uma porta entre 1 e 65535.",
            FormError::Duplicate => "Esta conta já foi adicionada.",
        }
    }
}

/// A conta do formulário, conferida contra as que já existem.
pub fn build_account(form: &AccountForm, existing: &[Account]) -> Result<Account, FormError> {
    let address = form.address.trim();
    if !is_valid_address(address) {
        return Err(FormError::InvalidAddress);
    }
    let id = address.to_lowercase();
    if existing.iter().any(|a| a.id == id) {
        return Err(FormError::Duplicate);
    }
    let servers = match form.advanced {
        true => read_advanced(form)?,
        false => discover(address).ok_or(FormError::UnknownProvider)?,
    };
    let username = match form.username.trim() {
        "" => address.to_string(),
        typed => typed.to_string(),
    };
    Ok(Account {
        id,
        name: address.to_string(),
        address: address.to_string(),
        display_name: form.display_name.trim().to_string(),
        username,
        imap: servers.imap,
        smtp: servers.smtp,
        signature: DEFAULT_SIGNATURE.to_string(),
    })
}

fn parse_port(text: &str) -> Result<u16, FormError> {
    text.trim().parse::<u16>().ok().filter(|p| *p > 0).ok_or(FormError::InvalidPort)
}

/// Os servidores digitados. O IMAP é sempre TLS desde o início.
fn read_advanced(form: &AccountForm) -> Result<ServerConfig, FormError> {
    let (imap_host, smtp_host) = (form.imap_host.trim(), form.smtp_host.trim());
    if imap_host.is_empty() || smtp_host.is_empty() {
        return Err(FormError::MissingServer);
    }
    Ok(ServerConfig {
        imap: Server { host: imap_host.to_string(), port: parse_port(&form.imap_port)?, security: Security::Tls },
        smtp: Server {
            host: smtp_host.to_string(),
            port: parse_port(&form.smtp_port)?,
            security: Security::parse(&form.smtp_security),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(address: &str) -> AccountForm {
        AccountForm { address: address.to_string(), display_name: "Ana Ribeiro".into(), ..AccountForm::default() }
    }

    #[test]
    fn known_provider_uses_discovered_servers() {
        let account = build_account(&form(" Ana@Gmail.com "), &[]).unwrap();
        assert_eq!(account.id, "ana@gmail.com");
        assert_eq!(account.address, "Ana@Gmail.com");
        assert_eq!(account.name, "Ana@Gmail.com");
        assert_eq!(account.username, "Ana@Gmail.com");
        assert_eq!(account.display_name, "Ana Ribeiro");
        assert_eq!(account.imap.host, "imap.gmail.com");
        assert_eq!(account.signature, DEFAULT_SIGNATURE);
    }

    #[test]
    fn invalid_address_is_refused() {
        assert_eq!(build_account(&form("ana"), &[]), Err(FormError::InvalidAddress));
    }

    #[test]
    fn unknown_provider_needs_advanced() {
        assert_eq!(build_account(&form("ana@empresa.com.br"), &[]), Err(FormError::UnknownProvider));
    }

    #[test]
    fn advanced_uses_the_typed_servers() {
        let f = AccountForm {
            advanced: true,
            username: "ana".into(),
            imap_host: " mail.empresa.com.br ".into(),
            imap_port: "993".into(),
            smtp_host: "mail.empresa.com.br".into(),
            smtp_port: "465".into(),
            smtp_security: "tls".into(),
            ..form("ana@empresa.com.br")
        };
        let account = build_account(&f, &[]).unwrap();
        assert_eq!(account.username, "ana");
        assert_eq!(account.imap, Server { host: "mail.empresa.com.br".into(), port: 993, security: Security::Tls });
        assert_eq!(account.smtp, Server { host: "mail.empresa.com.br".into(), port: 465, security: Security::Tls });
    }

    #[test]
    fn advanced_validates_servers_and_ports() {
        let base = AccountForm {
            advanced: true,
            imap_port: "993".into(),
            smtp_port: "587".into(),
            ..form("ana@empresa.com.br")
        };
        assert_eq!(build_account(&base, &[]), Err(FormError::MissingServer));
        let bad_port =
            AccountForm { imap_host: "a".into(), smtp_host: "b".into(), imap_port: "99999".into(), ..base.clone() };
        assert_eq!(build_account(&bad_port, &[]), Err(FormError::InvalidPort));
        let empty_user = AccountForm { imap_host: "a".into(), smtp_host: "b".into(), ..base };
        assert_eq!(build_account(&empty_user, &[]).unwrap().username, "ana@empresa.com.br");
    }

    #[test]
    fn duplicate_is_refused() {
        let first = build_account(&form("ana@gmail.com"), &[]).unwrap();
        assert_eq!(build_account(&form("ANA@gmail.com"), &[first]), Err(FormError::Duplicate));
    }

    #[test]
    fn accounts_round_trip() {
        let accounts = vec![build_account(&form("ana@gmail.com"), &[]).unwrap()];
        assert_eq!(parse_accounts(&serialize_accounts(&accounts)), Some(accounts));
        assert_eq!(parse_accounts("{\"version\":9,\"accounts\":[]}"), None);
        assert_eq!(parse_accounts("lixo"), None);
    }

    #[test]
    fn server_config_is_used_as_is() {
        let config: ServerConfig = discover("a@terra.com.br").unwrap();
        let account = build_account(&form("a@terra.com.br"), &[]).unwrap();
        assert_eq!((account.imap, account.smtp), (config.imap, config.smtp));
    }
}
