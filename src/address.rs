//! Endereços: "Ana Ribeiro <ana@exemplo.com.br>" de ida e de volta, e a
//! lista de destinatários digitada no campo Para.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub address: String,
}

impl Address {
    pub fn new(name: &str, address: &str) -> Self {
        Self { name: name.trim().to_string(), address: address.trim().to_string() }
    }

    /// O que aparece na lista: o nome, ou o endereço se não houver nome.
    pub fn label(&self) -> &str {
        match self.name.is_empty() {
            true => &self.address,
            false => &self.name,
        }
    }

    pub fn is_same(&self, address: &str) -> bool {
        self.address.trim().eq_ignore_ascii_case(address.trim())
    }
}

/// Um endereço que dá para usar: algo@dominio.tld, sem espaços.
pub fn is_valid_address(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else { return false };
    let has_bad_char = text.chars().any(|c| c.is_whitespace() || matches!(c, '<' | '>' | ',' | ';'));
    let labels_ok = domain.split('.').count() >= 2 && domain.split('.').all(|label| !label.is_empty());
    !local.is_empty() && !domain.contains('@') && labels_ok && !has_bad_char
}

/// O nome precisa de aspas quando tem separadores ou aspas.
fn needs_quotes(name: &str) -> bool {
    name.chars().any(|c| matches!(c, ',' | ';' | '"' | '<' | '>' | '@' | ':'))
}

/// "Ana Ribeiro <ana@x.com>", ou só o endereço quando não há nome.
pub fn format_address(address: &Address) -> String {
    let name = address.name.trim();
    match (name.is_empty(), needs_quotes(name)) {
        (true, _) => address.address.clone(),
        (false, true) => format!("\"{}\" <{}>", name.replace('"', ""), address.address),
        (false, false) => format!("{name} <{}>", address.address),
    }
}

/// Os destinatários separados por "; ".
pub fn format_recipients(addresses: &[Address]) -> String {
    addresses.iter().map(format_address).collect::<Vec<_>>().join("; ")
}

/// Corta nos "," e ";" que não estão entre aspas nem entre <>.
fn split_recipients(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let (mut start, mut quoted, mut angled) = (0, false, false);
    for (i, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '<' if !quoted => angled = true,
            '>' if !quoted => angled = false,
            ',' | ';' if !quoted && !angled => {
                pieces.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    pieces.push(&text[start..]);
    pieces
}

/// Um destinatário: "Nome <endereço>", "<endereço>" ou só o endereço.
fn parse_recipient(piece: &str) -> Option<Address> {
    let (name, address) = match (piece.rfind('<'), piece.ends_with('>')) {
        (Some(open), true) => (piece[..open].trim().trim_matches('"'), &piece[open + 1..piece.len() - 1]),
        _ => ("", piece),
    };
    is_valid_address(address.trim()).then(|| Address::new(name, address))
}

/// Lê "ana@x.com; Bruno <bruno@y.com>, <c@z.com>". Separadores: "," e ";"
/// (fora de aspas e de <>). `Err` traz o pedaço que não é um endereço.
pub fn parse_recipients(text: &str) -> Result<Vec<Address>, String> {
    split_recipients(text)
        .into_iter()
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .map(|piece| parse_recipient(piece).ok_or_else(|| piece.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_prefers_the_name() {
        assert_eq!(Address::new("Ana", "ana@x.com").label(), "Ana");
        assert_eq!(Address::new("", "ana@x.com").label(), "ana@x.com");
    }

    #[test]
    fn is_same_ignores_case() {
        assert!(Address::new("", "Ana@X.com").is_same("ana@x.COM"));
        assert!(!Address::new("", "ana@x.com").is_same("bia@x.com"));
    }

    #[test]
    fn is_valid_address_accepts_normal_addresses() {
        assert!(is_valid_address("ana@exemplo.com.br"));
        assert!(is_valid_address("ana.ribeiro+news@x.io"));
    }

    #[test]
    fn is_valid_address_rejects_the_rest() {
        for bad in ["", "ana", "ana@", "@x.com", "ana@x", "a b@x.com", "ana@@x.com", "ana@x.com.", "ana@.com"] {
            assert!(!is_valid_address(bad), "{bad}");
        }
    }

    #[test]
    fn format_address_with_and_without_name() {
        assert_eq!(format_address(&Address::new("Ana Ribeiro", "ana@x.com")), "Ana Ribeiro <ana@x.com>");
        assert_eq!(format_address(&Address::new("", "ana@x.com")), "ana@x.com");
        assert_eq!(format_address(&Address::new("Ribeiro, Ana", "ana@x.com")), "\"Ribeiro, Ana\" <ana@x.com>");
    }

    #[test]
    fn format_recipients_joins_with_semicolons() {
        let list = [Address::new("Ana", "ana@x.com"), Address::new("", "b@y.com")];
        assert_eq!(format_recipients(&list), "Ana <ana@x.com>; b@y.com");
    }

    #[test]
    fn parse_recipients_reads_mixed_forms() {
        let parsed = parse_recipients(" ana@x.com; Bruno Lima <bruno@y.com>, <c@z.com>;; ").unwrap();
        assert_eq!(
            parsed,
            vec![Address::new("", "ana@x.com"), Address::new("Bruno Lima", "bruno@y.com"), Address::new("", "c@z.com")]
        );
    }

    #[test]
    fn parse_recipients_keeps_commas_inside_quotes() {
        let parsed = parse_recipients("\"Ribeiro, Ana\" <ana@x.com>").unwrap();
        assert_eq!(parsed, vec![Address::new("Ribeiro, Ana", "ana@x.com")]);
    }

    #[test]
    fn parse_recipients_reports_the_bad_piece() {
        assert_eq!(parse_recipients("ana@x.com; fulano"), Err("fulano".to_string()));
    }

    #[test]
    fn parse_recipients_of_empty_text_is_empty() {
        assert_eq!(parse_recipients("  "), Ok(vec![]));
    }
}
