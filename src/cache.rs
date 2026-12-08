//! O cache local de cada pasta (~/.local/share/mosaic/mail/<conta>/<pasta>.json),
//! para a lista abrir na hora, mesmo sem rede, e a junção com o que a
//! sincronização trouxe.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::message::Message;

const VERSION: u32 = 1;
/// Mensagens guardadas por pasta.
pub const MAX_MESSAGES: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedFolder {
    pub version: u32,
    pub folder: String,
    /// UIDVALIDITY do servidor: se mudar, os UIDs antigos não valem mais.
    pub uid_validity: u32,
    pub messages: Vec<Message>,
}

impl CachedFolder {
    pub fn new(folder: &str) -> Self {
        Self { version: VERSION, folder: folder.to_string(), uid_validity: 0, messages: Vec::new() }
    }
}

pub fn serialize_folder(folder: &CachedFolder) -> String {
    serde_json::to_string(folder).unwrap_or_default()
}

/// `None` se o arquivo for de outra versão ou não der para ler.
pub fn parse_folder(text: &str) -> Option<CachedFolder> {
    serde_json::from_str::<CachedFolder>(text).ok().filter(|f| f.version == VERSION)
}

/// Nome de arquivo seguro para uma pasta IMAP: letras, números e "-"
/// passam; o resto (inclusive "_") vira "_xx", o hexadecimal do byte, para
/// dois nomes diferentes nunca darem no mesmo arquivo.
pub fn folder_file_name(folder: &str) -> String {
    let safe: String = folder
        .bytes()
        .map(|b| match b.is_ascii_alphanumeric() || b == b'-' {
            true => char::from(b).to_string(),
            false => format!("_{b:02x}"),
        })
        .collect();
    format!("{safe}.json")
}

/// Marcas de uma mensagem no servidor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlagState {
    pub uid: u32,
    pub seen: bool,
    pub flagged: bool,
}

/// O que uma sincronização trouxe de uma pasta.
#[derive(Debug, Clone, Default)]
pub struct FolderUpdate {
    pub uid_validity: u32,
    /// Mensagens que o cache ainda não tinha.
    pub fetched: Vec<Message>,
    /// As marcas atuais das mensagens na janela sincronizada.
    pub flags: Vec<FlagState>,
    /// Todos os UIDs que ainda existem na janela sincronizada; os do cache
    /// que estão nessa faixa e não aparecem aqui foram apagados.
    pub present: Vec<u32>,
    /// O menor UID da janela sincronizada.
    pub window_start: u32,
}

/// Junta o cache com a sincronização. Devolve a pasta nova e os UIDs das
/// mensagens novas não lidas (para avisar). Na primeira sincronização
/// (cache vazio) ninguém é avisado.
pub fn merge_folder(cached: &CachedFolder, update: FolderUpdate) -> (CachedFolder, Vec<u32>) {
    let same_validity = cached.uid_validity == update.uid_validity;
    let notify = same_validity && cached.uid_validity != 0 && !cached.messages.is_empty();
    let present: HashSet<u32> = update.present.iter().copied().collect();
    let still_there = |m: &&Message| m.uid < update.window_start || present.contains(&m.uid);
    let mut messages: Vec<Message> = match same_validity {
        true => cached.messages.iter().filter(still_there).cloned().collect(),
        false => Vec::new(),
    };
    for state in &update.flags {
        if let Some(m) = messages.iter_mut().find(|m| m.uid == state.uid) {
            m.seen = state.seen;
            m.flagged = state.flagged;
        }
    }
    let known: HashSet<u32> = messages.iter().map(|m| m.uid).collect();
    let fresh: Vec<Message> = update.fetched.into_iter().filter(|m| !known.contains(&m.uid)).collect();
    let unseen: Vec<u32> = fresh.iter().filter(|m| notify && !m.seen).map(|m| m.uid).collect();
    messages.extend(fresh);
    messages.sort_by(|a, b| b.date.cmp(&a.date).then(b.uid.cmp(&a.uid)));
    messages.truncate(MAX_MESSAGES);
    let folder =
        CachedFolder { version: VERSION, folder: cached.folder.clone(), uid_validity: update.uid_validity, messages };
    (folder, unseen)
}

/// Os UIDs que o cache já tem, para a sincronização só buscar os novos.
pub fn known_uids(cached: &CachedFolder) -> HashSet<u32> {
    cached.messages.iter().map(|m| m.uid).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(uid: u32, date: i64, seen: bool) -> Message {
        Message { uid, date, seen, subject: format!("m{uid}"), ..Message::default() }
    }

    fn cached(uid_validity: u32, messages: Vec<Message>) -> CachedFolder {
        CachedFolder { uid_validity, messages, ..CachedFolder::new("INBOX") }
    }

    #[test]
    fn round_trips() {
        let folder = cached(7, vec![message(1, 10, true)]);
        assert_eq!(parse_folder(&serialize_folder(&folder)), Some(folder));
    }

    #[test]
    fn other_versions_and_garbage_are_ignored() {
        assert_eq!(parse_folder("{\"version\":2,\"folder\":\"x\",\"uid_validity\":1,\"messages\":[]}"), None);
        assert_eq!(parse_folder("não é json"), None);
    }

    #[test]
    fn folder_file_names_are_safe() {
        assert_eq!(folder_file_name("INBOX"), "INBOX.json");
        assert_eq!(folder_file_name("[Gmail]/Sent Mail"), "_5bGmail_5d_2fSent_20Mail.json");
        assert_eq!(folder_file_name("Itens_Excluídos"), "Itens_5fExclu_c3_addos.json");
        assert_eq!(folder_file_name(".."), "_2e_2e.json");
    }

    #[test]
    fn merge_adds_new_messages_newest_first_and_reports_unseen() {
        let old = cached(7, vec![message(1, 10, true)]);
        let update = FolderUpdate {
            uid_validity: 7,
            fetched: vec![message(2, 20, false), message(3, 30, true)],
            flags: vec![FlagState { uid: 1, seen: true, flagged: false }],
            present: vec![1, 2, 3],
            window_start: 1,
        };
        let (merged, fresh) = merge_folder(&old, update);
        assert_eq!(merged.messages.iter().map(|m| m.uid).collect::<Vec<_>>(), vec![3, 2, 1]);
        assert_eq!(fresh, vec![2]);
        assert_eq!(merged.uid_validity, 7);
    }

    #[test]
    fn merge_applies_flags_and_drops_deleted() {
        let old = cached(7, vec![message(1, 10, false), message(2, 20, false), message(3, 30, false)]);
        let update = FolderUpdate {
            uid_validity: 7,
            fetched: vec![],
            flags: vec![
                FlagState { uid: 1, seen: true, flagged: true },
                FlagState { uid: 3, seen: false, flagged: false },
            ],
            present: vec![1, 3],
            window_start: 1,
        };
        let (merged, fresh) = merge_folder(&old, update);
        assert_eq!(merged.messages.iter().map(|m| m.uid).collect::<Vec<_>>(), vec![3, 1]);
        assert!(merged.messages[1].seen && merged.messages[1].flagged);
        assert!(fresh.is_empty());
    }

    #[test]
    fn merge_keeps_old_messages_below_the_window() {
        let old = cached(7, vec![message(1, 10, true), message(50, 20, true)]);
        let update = FolderUpdate { uid_validity: 7, present: vec![50], window_start: 40, ..FolderUpdate::default() };
        let (merged, _) = merge_folder(&old, update);
        assert_eq!(merged.messages.len(), 2);
    }

    #[test]
    fn first_sync_does_not_notify() {
        let update = FolderUpdate {
            uid_validity: 7,
            fetched: vec![message(1, 10, false)],
            present: vec![1],
            window_start: 1,
            ..FolderUpdate::default()
        };
        let (merged, fresh) = merge_folder(&CachedFolder::new("INBOX"), update);
        assert_eq!(merged.messages.len(), 1);
        assert!(fresh.is_empty());
    }

    #[test]
    fn new_uid_validity_drops_the_old_cache() {
        let old = cached(7, vec![message(1, 10, true)]);
        let update = FolderUpdate {
            uid_validity: 8,
            fetched: vec![message(5, 50, false)],
            present: vec![5],
            window_start: 5,
            ..FolderUpdate::default()
        };
        let (merged, fresh) = merge_folder(&old, update);
        assert_eq!(merged.messages.iter().map(|m| m.uid).collect::<Vec<_>>(), vec![5]);
        assert_eq!(merged.uid_validity, 8);
        assert!(fresh.is_empty());
    }

    #[test]
    fn merge_keeps_at_most_the_limit() {
        let many: Vec<Message> = (1..=MAX_MESSAGES as u32 + 5).map(|uid| message(uid, i64::from(uid), true)).collect();
        let old = cached(7, many);
        let (merged, _) =
            merge_folder(&old, FolderUpdate { uid_validity: 7, window_start: u32::MAX, ..FolderUpdate::default() });
        assert_eq!(merged.messages.len(), MAX_MESSAGES);
        assert_eq!(merged.messages[0].uid, MAX_MESSAGES as u32 + 5);
    }

    #[test]
    fn known_uids_lists_the_cache() {
        let folder = cached(7, vec![message(1, 10, true), message(4, 20, true)]);
        assert_eq!(known_uids(&folder), HashSet::from([1, 4]));
    }
}
