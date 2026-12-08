//! Sugestões do campo Para a partir dos contatos do app Pessoas
//! (~/.local/share/mosaic/contacts.json, versão 1), e a troca do pedaço
//! que se está digitando pela sugestão escolhida.

use serde::{Deserialize, Serialize};

use crate::address::{Address, format_address};
use crate::text::normalize_text;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    pub name: String,
    pub address: String,
}

#[derive(Deserialize)]
struct Book {
    version: u32,
    #[serde(default)]
    contacts: Vec<Contact>,
}

#[derive(Deserialize)]
struct Contact {
    #[serde(default)]
    first_name: String,
    #[serde(default)]
    last_name: String,
    #[serde(default)]
    company: String,
    #[serde(default)]
    emails: Vec<Email>,
}

#[derive(Deserialize)]
struct Email {
    #[serde(default)]
    address: String,
}

/// Um par nome/endereço por email de cada contato. Arquivo de outra
/// versão ou ilegível: nenhum.
pub fn parse_contacts(text: &str) -> Vec<Suggestion> {
    let Ok(book) = serde_json::from_str::<Book>(text) else { return Vec::new() };
    if book.version != 1 {
        return Vec::new();
    }
    book.contacts.iter().flat_map(build_suggestions).collect()
}

fn contact_name(contact: &Contact) -> String {
    let full = format!("{} {}", contact.first_name.trim(), contact.last_name.trim());
    match full.trim() {
        "" => contact.company.trim().to_string(),
        name => name.to_string(),
    }
}

fn build_suggestions(contact: &Contact) -> Vec<Suggestion> {
    let name = contact_name(contact);
    contact
        .emails
        .iter()
        .map(|e| e.address.trim())
        .filter(|a| !a.is_empty())
        .map(|address| Suggestion { name: name.clone(), address: address.to_string() })
        .collect()
}

fn is_match(suggestion: &Suggestion, query: &str) -> bool {
    let name = normalize_text(&suggestion.name);
    let address = suggestion.address.to_lowercase();
    address.starts_with(query) || name.starts_with(query) || name.split_whitespace().any(|w| w.starts_with(query))
}

/// Contatos cujo nome (qualquer palavra) ou endereço começa com a busca.
pub fn find_suggestions(list: &[Suggestion], query: &str, limit: usize) -> Vec<Suggestion> {
    let query = normalize_text(query.trim());
    if query.is_empty() {
        return Vec::new();
    }
    list.iter().filter(|s| is_match(s, &query)).take(limit).cloned().collect()
}

/// O pedaço depois do último "," ou ";": o que se está digitando.
pub fn last_token(text: &str) -> &str {
    let start = text.rfind([',', ';']).map_or(0, |at| at + 1);
    text[start..].trim()
}

/// Troca o último pedaço pela sugestão e deixa o campo pronto para o próximo.
pub fn replace_last_token(text: &str, suggestion: &Suggestion) -> String {
    let start = text.rfind([',', ';']).map_or(0, |at| at + 1);
    let kept = text[..start].trim_end_matches([',', ';', ' ']);
    let formatted = format_address(&Address::new(&suggestion.name, &suggestion.address));
    match kept.is_empty() {
        true => format!("{formatted}; "),
        false => format!("{kept}; {formatted}; "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOK: &str = r#"{"version":1,"contacts":[
        {"id":"1","first_name":"Ana","last_name":"Ribeiro","company":"","phones":[],
         "emails":[{"kind":"pessoal","address":"ana@x.com"},{"kind":"comercial","address":"ana@empresa.com"}]},
        {"id":"2","first_name":"Érico","last_name":"Lima","emails":[{"kind":"pessoal","address":"erico@y.com"}]},
        {"id":"3","first_name":"","last_name":"","company":"Padaria","emails":[{"kind":"outro","address":"contato@padaria.com"}]},
        {"id":"4","first_name":"Sem","last_name":"Email","emails":[]}
    ]}"#;

    fn suggestion(name: &str, address: &str) -> Suggestion {
        Suggestion { name: name.to_string(), address: address.to_string() }
    }

    #[test]
    fn parse_contacts_flattens_emails() {
        let list = parse_contacts(BOOK);
        assert_eq!(
            list,
            vec![
                suggestion("Ana Ribeiro", "ana@x.com"),
                suggestion("Ana Ribeiro", "ana@empresa.com"),
                suggestion("Érico Lima", "erico@y.com"),
                suggestion("Padaria", "contato@padaria.com"),
            ]
        );
    }

    #[test]
    fn parse_contacts_ignores_other_versions() {
        assert!(parse_contacts("{\"version\":2,\"contacts\":[]}").is_empty());
        assert!(parse_contacts("x").is_empty());
    }

    #[test]
    fn find_matches_name_words_and_address() {
        let list = parse_contacts(BOOK);
        assert_eq!(find_suggestions(&list, "rib", 5).len(), 2);
        assert_eq!(find_suggestions(&list, "eri", 5), vec![suggestion("Érico Lima", "erico@y.com")]);
        assert_eq!(find_suggestions(&list, "contato@", 5), vec![suggestion("Padaria", "contato@padaria.com")]);
        assert_eq!(find_suggestions(&list, "ana", 1).len(), 1);
        assert!(find_suggestions(&list, " ", 5).is_empty());
        assert!(find_suggestions(&list, "x.com", 5).is_empty());
    }

    #[test]
    fn last_token_is_after_the_last_separator() {
        assert_eq!(last_token("ana@x.com; bru"), "bru");
        assert_eq!(last_token(" car"), "car");
        assert_eq!(last_token("a@x.com, "), "");
    }

    #[test]
    fn replace_last_token_inserts_the_formatted_address() {
        let s = suggestion("Bruno Lima", "bruno@y.com");
        assert_eq!(replace_last_token("ana@x.com; bru", &s), "ana@x.com; Bruno Lima <bruno@y.com>; ");
        assert_eq!(replace_last_token("bru", &s), "Bruno Lima <bruno@y.com>; ");
    }
}
