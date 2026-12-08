//! O arquivo de senhas usado quando o Secret Service (chaveiro da sessão)
//! não está disponível: ~/.local/share/mosaic/mail/passwords.json, com
//! permissão 0600.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const VERSION: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
struct PasswordFile {
    version: u32,
    passwords: BTreeMap<String, String>,
}

/// Senhas por id de conta. Arquivo de outra versão ou ilegível: nenhuma.
pub fn parse_passwords(text: &str) -> BTreeMap<String, String> {
    serde_json::from_str::<PasswordFile>(text)
        .ok()
        .filter(|f| f.version == VERSION)
        .map(|f| f.passwords)
        .unwrap_or_default()
}

pub fn serialize_passwords(passwords: &BTreeMap<String, String>) -> String {
    let file = PasswordFile { version: VERSION, passwords: passwords.clone() };
    serde_json::to_string_pretty(&file).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let passwords = BTreeMap::from([("ana@x.com".to_string(), "s3nh@ \"forte\"".to_string())]);
        assert_eq!(parse_passwords(&serialize_passwords(&passwords)), passwords);
    }

    #[test]
    fn ignores_other_versions_and_garbage() {
        assert!(parse_passwords("{\"version\":2,\"passwords\":{\"a\":\"b\"}}").is_empty());
        assert!(parse_passwords("").is_empty());
    }
}
