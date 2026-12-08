//! Conversas: mensagens com o mesmo assunto, tirando os "Re:", "Fwd:",
//! "RES:", "ENC:" da frente, ficam juntas, a mais nova primeiro.

use crate::message::Message;
use crate::text::normalize_text;

/// Prefixos de resposta e encaminhamento, em minúsculas e sem acento.
const PREFIXES: [&str; 9] = ["re", "res", "fw", "fwd", "enc", "tr", "aw", "wg", "rv"];

/// O assunto sem os prefixos de resposta ("RE: Fwd: Oi" → "Oi").
pub fn strip_subject_prefixes(subject: &str) -> &str {
    let mut rest = subject.trim();
    while let Some(next) = strip_one_prefix(rest) {
        rest = next.trim_start();
    }
    rest.trim_end()
}

/// Tira um "Re:" (ou "Re[2]:") do começo, se houver.
fn strip_one_prefix(subject: &str) -> Option<&str> {
    let (head, rest) = subject.split_once(':')?;
    let word = head.split('[').next().unwrap_or_default().trim().to_lowercase();
    let counter_ok = head.find('[').is_none_or(|open| head[open..].ends_with(']'));
    (PREFIXES.contains(&word.as_str()) && counter_ok).then_some(rest)
}

/// A chave da conversa: o assunto sem prefixos, minúsculo e sem acento.
pub fn conversation_key(subject: &str) -> String {
    normalize_text(strip_subject_prefixes(subject))
}

#[derive(Debug)]
pub struct Conversation<'a> {
    /// A mais nova primeiro.
    pub messages: Vec<&'a Message>,
}

impl Conversation<'_> {
    pub fn latest(&self) -> &Message {
        self.messages[0]
    }
}

/// Agrupa por assunto. Mensagens sem assunto ficam sozinhas. As conversas
/// vêm da mais recente para a mais antiga.
pub fn group_conversations(messages: &[Message]) -> Vec<Conversation<'_>> {
    let mut sorted: Vec<&Message> = messages.iter().collect();
    sorted.sort_by(|a, b| b.date.cmp(&a.date));
    let mut groups: Vec<(String, Conversation)> = Vec::new();
    for message in sorted {
        let key = conversation_key(&message.subject);
        let existing = (!key.is_empty()).then(|| groups.iter_mut().find(|(k, _)| *k == key)).flatten();
        match existing {
            Some((_, conversation)) => conversation.messages.push(message),
            None => groups.push((key, Conversation { messages: vec![message] })),
        }
    }
    groups.into_iter().map(|(_, conversation)| conversation).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(uid: u32, subject: &str, date: i64) -> Message {
        Message { uid, subject: subject.to_string(), date, ..Message::default() }
    }

    #[test]
    fn strips_reply_and_forward_prefixes() {
        assert_eq!(strip_subject_prefixes("Re: Reunião"), "Reunião");
        assert_eq!(strip_subject_prefixes("RES: ENC: Fwd: Reunião"), "Reunião");
        assert_eq!(strip_subject_prefixes("re:reunião"), "reunião");
        assert_eq!(strip_subject_prefixes("Fw:   Orçamento "), "Orçamento");
        assert_eq!(strip_subject_prefixes("Re[2]: Orçamento"), "Orçamento");
    }

    #[test]
    fn keeps_words_that_only_look_like_prefixes() {
        assert_eq!(strip_subject_prefixes("Recibo de compra"), "Recibo de compra");
        assert_eq!(strip_subject_prefixes("Trabalho: entrega"), "Trabalho: entrega");
        assert_eq!(strip_subject_prefixes("Re:"), "");
    }

    #[test]
    fn key_ignores_case_and_accents() {
        assert_eq!(conversation_key("RE: Reunião de AMANHÃ"), conversation_key("reuniao de amanha"));
    }

    #[test]
    fn groups_by_subject_newest_first() {
        let messages = vec![
            message(1, "Reunião", 100),
            message(2, "Pedido", 150),
            message(3, "RE: Reunião", 200),
            message(4, "", 300),
            message(5, "", 50),
        ];
        let groups = group_conversations(&messages);
        let uids: Vec<Vec<u32>> = groups.iter().map(|c| c.messages.iter().map(|m| m.uid).collect()).collect();
        assert_eq!(uids, vec![vec![4], vec![3, 1], vec![2], vec![5]]);
        assert_eq!(groups[1].latest().uid, 3);
    }
}
