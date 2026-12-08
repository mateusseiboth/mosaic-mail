//! Servidores IMAP e SMTP dos provedores conhecidos, pelo domínio do
//! endereço. Para os outros a tela pede a configuração avançada.

use serde::{Deserialize, Serialize};

/// Como a conexão é protegida: TLS desde o início (993, 465) ou STARTTLS
/// depois de conectar (587).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Security {
    #[default]
    Tls,
    StartTls,
}

impl Security {
    pub fn parse(text: &str) -> Self {
        match text.trim().to_ascii_lowercase().as_str() {
            "starttls" => Security::StartTls,
            _ => Security::Tls,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub security: Security,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerConfig {
    pub imap: Server,
    pub smtp: Server,
}

/// Um provedor: os domínios que ele atende e os dois servidores.
struct Provider {
    domains: &'static [&'static str],
    imap: (&'static str, u16, Security),
    smtp: (&'static str, u16, Security),
}

const PROVIDERS: [Provider; 7] = [
    Provider {
        domains: &["gmail.com", "googlemail.com"],
        imap: ("imap.gmail.com", 993, Security::Tls),
        smtp: ("smtp.gmail.com", 465, Security::Tls),
    },
    Provider {
        domains: &["outlook.com", "outlook.com.br", "hotmail.com", "hotmail.com.br", "live.com", "msn.com"],
        imap: ("outlook.office365.com", 993, Security::Tls),
        smtp: ("smtp-mail.outlook.com", 587, Security::StartTls),
    },
    Provider {
        domains: &["yahoo.com", "yahoo.com.br", "ymail.com", "rocketmail.com"],
        imap: ("imap.mail.yahoo.com", 993, Security::Tls),
        smtp: ("smtp.mail.yahoo.com", 465, Security::Tls),
    },
    Provider {
        domains: &["icloud.com", "me.com", "mac.com"],
        imap: ("imap.mail.me.com", 993, Security::Tls),
        smtp: ("smtp.mail.me.com", 587, Security::StartTls),
    },
    Provider {
        domains: &["uol.com.br"],
        imap: ("imap.uol.com.br", 993, Security::Tls),
        smtp: ("smtps.uol.com.br", 587, Security::StartTls),
    },
    Provider {
        domains: &["bol.com.br"],
        imap: ("imap.bol.com.br", 993, Security::Tls),
        smtp: ("smtps.bol.com.br", 587, Security::StartTls),
    },
    Provider {
        domains: &["terra.com.br"],
        imap: ("imap.terra.com.br", 993, Security::Tls),
        smtp: ("smtp.terra.com.br", 587, Security::StartTls),
    },
];

fn build_server((host, port, security): (&str, u16, Security)) -> Server {
    Server { host: host.to_string(), port, security }
}

/// O domínio em minúsculas ("Ana@Gmail.COM" → "gmail.com").
pub fn domain_of(address: &str) -> Option<String> {
    let (_, domain) = address.trim().rsplit_once('@')?;
    (!domain.is_empty()).then(|| domain.to_ascii_lowercase())
}

/// Os servidores de um provedor conhecido, ou `None`.
pub fn discover(address: &str) -> Option<ServerConfig> {
    let domain = domain_of(address)?;
    let provider = PROVIDERS.iter().find(|p| p.domains.contains(&domain.as_str()))?;
    Some(ServerConfig { imap: build_server(provider.imap), smtp: build_server(provider.smtp) })
}

/// Ponto de partida da configuração avançada: imap.<domínio> e smtp.<domínio>.
pub fn guess_servers(address: &str) -> ServerConfig {
    let domain = domain_of(address).unwrap_or_default();
    ServerConfig {
        imap: Server { host: format!("imap.{domain}"), port: 993, security: Security::Tls },
        smtp: Server { host: format!("smtp.{domain}"), port: 587, security: Security::StartTls },
    }
}

/// Se o servidor já guarda uma cópia do que sai pelo SMTP nos enviados
/// (Gmail e Outlook guardam; os outros precisam do APPEND).
pub fn saves_sent_copy(address: &str) -> bool {
    let Some(config) = discover(address) else { return false };
    matches!(config.imap.host.as_str(), "imap.gmail.com" | "outlook.office365.com")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(host: &str, port: u16, security: Security) -> Server {
        Server { host: host.to_string(), port, security }
    }

    #[test]
    fn domain_of_lowercases_and_needs_an_at() {
        assert_eq!(domain_of(" Ana@Gmail.COM "), Some("gmail.com".to_string()));
        assert_eq!(domain_of("ana"), None);
        assert_eq!(domain_of("ana@"), None);
    }

    #[test]
    fn discover_gmail() {
        let config = discover("ana@gmail.com").unwrap();
        assert_eq!(config.imap, server("imap.gmail.com", 993, Security::Tls));
        assert_eq!(config.smtp, server("smtp.gmail.com", 465, Security::Tls));
        assert_eq!(discover("ana@googlemail.com"), Some(config));
    }

    #[test]
    fn discover_outlook_family() {
        for address in
            ["a@outlook.com", "a@hotmail.com", "a@hotmail.com.br", "a@live.com", "a@msn.com", "a@outlook.com.br"]
        {
            let config = discover(address).unwrap();
            assert_eq!(config.imap, server("outlook.office365.com", 993, Security::Tls), "{address}");
            assert_eq!(config.smtp, server("smtp-mail.outlook.com", 587, Security::StartTls), "{address}");
        }
    }

    #[test]
    fn discover_yahoo_and_icloud() {
        let yahoo = discover("a@yahoo.com.br").unwrap();
        assert_eq!(yahoo.imap, server("imap.mail.yahoo.com", 993, Security::Tls));
        assert_eq!(yahoo.smtp, server("smtp.mail.yahoo.com", 465, Security::Tls));
        let icloud = discover("a@me.com").unwrap();
        assert_eq!(icloud.imap, server("imap.mail.me.com", 993, Security::Tls));
        assert_eq!(icloud.smtp, server("smtp.mail.me.com", 587, Security::StartTls));
        assert_eq!(discover("a@icloud.com"), Some(icloud));
    }

    #[test]
    fn discover_brazilian_providers() {
        let uol = discover("a@uol.com.br").unwrap();
        assert_eq!(uol.imap, server("imap.uol.com.br", 993, Security::Tls));
        assert_eq!(uol.smtp, server("smtps.uol.com.br", 587, Security::StartTls));
        let bol = discover("a@bol.com.br").unwrap();
        assert_eq!(bol.imap, server("imap.bol.com.br", 993, Security::Tls));
        assert_eq!(bol.smtp, server("smtps.bol.com.br", 587, Security::StartTls));
        let terra = discover("a@terra.com.br").unwrap();
        assert_eq!(terra.imap, server("imap.terra.com.br", 993, Security::Tls));
        assert_eq!(terra.smtp, server("smtp.terra.com.br", 587, Security::StartTls));
    }

    #[test]
    fn discover_unknown_domain_is_none() {
        assert_eq!(discover("ana@minhaempresa.com.br"), None);
        assert_eq!(discover("sem-arroba"), None);
    }

    #[test]
    fn guess_servers_uses_the_domain() {
        let config = guess_servers("ana@minhaempresa.com.br");
        assert_eq!(config.imap, server("imap.minhaempresa.com.br", 993, Security::Tls));
        assert_eq!(config.smtp, server("smtp.minhaempresa.com.br", 587, Security::StartTls));
    }

    #[test]
    fn saves_sent_copy_for_gmail_and_outlook_only() {
        assert!(saves_sent_copy("a@gmail.com"));
        assert!(saves_sent_copy("a@hotmail.com"));
        assert!(!saves_sent_copy("a@uol.com.br"));
        assert!(!saves_sent_copy("a@empresa.com.br"));
    }

    #[test]
    fn security_parse_defaults_to_tls() {
        assert_eq!(Security::parse("starttls"), Security::StartTls);
        assert_eq!(Security::parse("tls"), Security::Tls);
        assert_eq!(Security::parse("?"), Security::Tls);
    }
}
