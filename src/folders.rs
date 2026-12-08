//! Pastas IMAP: o tipo de cada uma (pelos atributos SPECIAL-USE ou pelo
//! nome), o nome em português para a tela, a ordem da lista e a
//! decodificação do UTF-7 modificado dos nomes (RFC 3501).

use serde::{Deserialize, Serialize};

use crate::text::normalize_text;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FolderKind {
    Inbox,
    Drafts,
    Sent,
    Archive,
    Junk,
    Trash,
    #[default]
    Other,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    /// O nome no servidor, como vai nos comandos IMAP.
    pub name: String,
    /// O nome na tela.
    pub title: String,
    pub kind: FolderKind,
    #[serde(default)]
    pub unread: u32,
}

/// Decodifica o UTF-7 modificado ("Itens Exclu&AO0-dos" → "Itens Excluídos").
pub fn decode_imap_utf7(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let shifted = &rest[at + 1..];
        let end = shifted.find('-').unwrap_or(shifted.len());
        out.push_str(&decode_shifted(&shifted[..end]));
        rest = shifted.get(end + 1..).unwrap_or_default();
    }
    out.push_str(rest);
    out
}

/// Um trecho entre "&" e "-": base64 modificado de UTF-16BE ("" é o "&").
fn decode_shifted(encoded: &str) -> String {
    if encoded.is_empty() {
        return "&".to_string();
    }
    let bytes = decode_base64(encoded);
    let units: Vec<u16> = bytes.chunks_exact(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
    String::from_utf16_lossy(&units)
}

fn base64_value(c: u8) -> Option<u32> {
    let value = match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b',' | b'/' => 63,
        _ => return None,
    };
    Some(u32::from(value))
}

/// Base64 sem "=" (o "/" do UTF-7 modificado é ",").
fn decode_base64(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for value in text.bytes().filter_map(base64_value) {
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    out
}

/// O tipo pelos atributos SPECIAL-USE (RFC 6154).
fn kind_from_attribute(attribute: &str) -> Option<FolderKind> {
    let kind = match attribute.to_ascii_lowercase().as_str() {
        "\\sent" => FolderKind::Sent,
        "\\trash" => FolderKind::Trash,
        "\\junk" => FolderKind::Junk,
        "\\drafts" => FolderKind::Drafts,
        "\\archive" => FolderKind::Archive,
        _ => return None,
    };
    Some(kind)
}

/// O tipo pelo último pedaço do nome, já sem acento e em minúsculas.
fn kind_from_name(leaf: &str) -> FolderKind {
    match leaf {
        "inbox" | "caixa de entrada" => FolderKind::Inbox,
        "sent" | "sent items" | "sent mail" | "sent messages" | "enviados" | "enviadas" | "itens enviados"
        | "mensagens enviadas" => FolderKind::Sent,
        "trash" | "deleted" | "deleted items" | "deleted messages" | "lixeira" | "excluidos" | "itens excluidos" => {
            FolderKind::Trash
        }
        "junk" | "spam" | "junk e-mail" | "junk email" | "bulk mail" | "lixo eletronico" => FolderKind::Junk,
        "drafts" | "draft" | "rascunhos" | "rascunho" => FolderKind::Drafts,
        "archive" | "archives" | "arquivo" | "arquivados" => FolderKind::Archive,
        _ => FolderKind::Other,
    }
}

/// O último pedaço do nome ("INBOX.Enviados" → "Enviados").
fn leaf_of<'a>(name: &'a str, delimiter: Option<&str>) -> &'a str {
    let split = |sep: &str| name.rsplit(sep).next().unwrap_or(name);
    match delimiter.filter(|d| !d.is_empty()) {
        Some(d) => split(d),
        None => name,
    }
}

/// O tipo da pasta: atributos `\Sent`, `\Trash`... primeiro, depois nomes
/// comuns em inglês e português.
pub fn classify(name: &str, attributes: &[String]) -> FolderKind {
    if let Some(kind) = attributes.iter().find_map(|a| kind_from_attribute(a)) {
        return kind;
    }
    if name.eq_ignore_ascii_case("inbox") {
        return FolderKind::Inbox;
    }
    let decoded = decode_imap_utf7(name);
    let leaf = decoded.rsplit(['/', '.']).next().unwrap_or(&decoded);
    kind_from_name(normalize_text(leaf.trim()).as_str())
}

fn kind_title(kind: FolderKind) -> Option<&'static str> {
    let title = match kind {
        FolderKind::Inbox => "caixa de entrada",
        FolderKind::Drafts => "rascunhos",
        FolderKind::Sent => "itens enviados",
        FolderKind::Archive => "arquivo",
        FolderKind::Junk => "lixo eletrônico",
        FolderKind::Trash => "itens excluídos",
        FolderKind::Other => return None,
    };
    Some(title)
}

/// A pasta pronta para a lista.
pub fn build_folder(name: &str, delimiter: Option<&str>, attributes: &[String]) -> Folder {
    let kind = classify(name, attributes);
    let title = kind_title(kind).map_or_else(|| decode_imap_utf7(leaf_of(name, delimiter)), String::from);
    Folder { name: name.to_string(), title, kind, unread: 0 }
}

/// Caixa de entrada, rascunhos, enviados, arquivo, lixo eletrônico,
/// excluídos e depois as outras em ordem alfabética.
pub fn sort_folders(folders: &mut [Folder]) {
    folders.sort_by_cached_key(|f| (f.kind, normalize_text(&f.title)));
}

pub fn find_folder(folders: &[Folder], kind: FolderKind) -> Option<&Folder> {
    folders.iter().find(|f| f.kind == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn decodes_modified_utf7() {
        assert_eq!(decode_imap_utf7("Itens Exclu&AO0-dos"), "Itens Excluídos");
        assert_eq!(decode_imap_utf7("Rascunhos"), "Rascunhos");
        assert_eq!(decode_imap_utf7("A &- B"), "A & B");
        assert_eq!(decode_imap_utf7("&ZeVnLIqe-"), "日本語");
        assert_eq!(decode_imap_utf7("Lixo Eletr&APQ-nico"), "Lixo Eletrônico");
    }

    #[test]
    fn classify_uses_special_use_first() {
        assert_eq!(classify("[Gmail]/Enviados", &attrs(&["\\HasNoChildren", "\\Sent"])), FolderKind::Sent);
        assert_eq!(classify("Qualquer", &attrs(&["\\Trash"])), FolderKind::Trash);
        assert_eq!(classify("Qualquer", &attrs(&["\\Junk"])), FolderKind::Junk);
        assert_eq!(classify("Qualquer", &attrs(&["\\Drafts"])), FolderKind::Drafts);
        assert_eq!(classify("Qualquer", &attrs(&["\\Archive"])), FolderKind::Archive);
    }

    #[test]
    fn classify_by_name() {
        assert_eq!(classify("INBOX", &[]), FolderKind::Inbox);
        assert_eq!(classify("inbox", &[]), FolderKind::Inbox);
        assert_eq!(classify("Sent Items", &[]), FolderKind::Sent);
        assert_eq!(classify("INBOX.Enviados", &[]), FolderKind::Sent);
        assert_eq!(classify("Itens Exclu&AO0-dos", &[]), FolderKind::Trash);
        assert_eq!(classify("Deleted Messages", &[]), FolderKind::Trash);
        assert_eq!(classify("Spam", &[]), FolderKind::Junk);
        assert_eq!(classify("Lixo Eletr&APQ-nico", &[]), FolderKind::Junk);
        assert_eq!(classify("Drafts", &[]), FolderKind::Drafts);
        assert_eq!(classify("Viagens", &[]), FolderKind::Other);
    }

    #[test]
    fn build_folder_titles() {
        assert_eq!(build_folder("INBOX", Some("/"), &[]).title, "caixa de entrada");
        assert_eq!(build_folder("[Gmail]/Sent Mail", Some("/"), &attrs(&["\\Sent"])).title, "itens enviados");
        assert_eq!(build_folder("Projetos/Mosaic", Some("/"), &[]).title, "Mosaic");
        assert_eq!(build_folder("INBOX.Viagens", Some("."), &[]).title, "Viagens");
        assert_eq!(build_folder("Arquivos &AOk-pocas", None, &[]).title, "Arquivos épocas");
    }

    #[test]
    fn sort_puts_known_folders_first() {
        let mut folders = vec![
            build_folder("Zeta", Some("/"), &[]),
            build_folder("Trash", Some("/"), &[]),
            build_folder("alfa", Some("/"), &[]),
            build_folder("Sent", Some("/"), &[]),
            build_folder("INBOX", Some("/"), &[]),
        ];
        sort_folders(&mut folders);
        let names: Vec<&str> = folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["INBOX", "Sent", "Trash", "alfa", "Zeta"]);
    }
}
