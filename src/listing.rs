//! As linhas das listas do pivot: "todos", "não lidos", "sinalizados" e
//! "urgentes", com ou sem conversas agrupadas, e a busca.

use serde::Serialize;

use crate::conversation::{Conversation, group_conversations};
use crate::date::format_list_time;
use crate::message::Message;
use crate::text::normalize_text;

/// Qual página do pivot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Unread,
    Flagged,
    Urgent,
}

impl Filter {
    #[cfg(test)]
    pub const ALL: [Filter; 4] = [Filter::All, Filter::Unread, Filter::Flagged, Filter::Urgent];

    pub fn matches(self, message: &Message) -> bool {
        match self {
            Filter::All => true,
            Filter::Unread => !message.seen,
            Filter::Flagged => message.flagged,
            Filter::Urgent => message.urgent,
        }
    }
}

/// Uma linha da lista. Numa conversa, os dados são da mensagem mais nova
/// e `uids` traz todas (a mais nova primeiro).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Row {
    pub uid: u32,
    pub uids: Vec<u32>,
    pub sender: String,
    pub subject: String,
    pub preview: String,
    pub time: String,
    pub unread: bool,
    pub flagged: bool,
    pub urgent: bool,
    pub attachment: bool,
    pub count: usize,
}

/// Quando as linhas são montadas: agora e o fuso.
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    pub now: i64,
    pub offset: i32,
}

/// As linhas de uma página. `messages` pode vir em qualquer ordem.
pub fn build_rows(messages: &[Message], filter: Filter, grouped: bool, clock: Clock) -> Vec<Row> {
    match grouped {
        true => group_conversations(messages)
            .iter()
            .filter(|c| c.messages.iter().any(|m| filter.matches(m)))
            .map(|c| build_conversation_row(c, clock))
            .collect(),
        false => single_rows(messages.iter().filter(|m| filter.matches(m)), clock),
    }
}

/// Uma linha por mensagem, a mais nova primeiro.
fn single_rows<'a>(messages: impl Iterator<Item = &'a Message>, clock: Clock) -> Vec<Row> {
    let mut sorted: Vec<&Message> = messages.collect();
    sorted.sort_by(|a, b| b.date.cmp(&a.date));
    sorted.into_iter().map(|m| build_row(m, clock)).collect()
}

fn build_row(message: &Message, clock: Clock) -> Row {
    let subject = match message.subject.trim().is_empty() {
        true => NO_SUBJECT.to_string(),
        false => message.subject.clone(),
    };
    Row {
        uid: message.uid,
        uids: vec![message.uid],
        sender: message.from.label().to_string(),
        subject,
        preview: message.preview.clone(),
        time: format_list_time(message.date, clock.now, clock.offset),
        unread: !message.seen,
        flagged: message.flagged,
        urgent: message.urgent,
        attachment: !message.attachments.is_empty(),
        count: 1,
    }
}

fn build_conversation_row(conversation: &Conversation, clock: Clock) -> Row {
    let messages = &conversation.messages;
    Row {
        uids: messages.iter().map(|m| m.uid).collect(),
        unread: messages.iter().any(|m| !m.seen),
        flagged: messages.iter().any(|m| m.flagged),
        urgent: messages.iter().any(|m| m.urgent),
        attachment: messages.iter().any(|m| !m.attachments.is_empty()),
        count: messages.len(),
        ..build_row(conversation.latest(), clock)
    }
}

/// O que a lista mostra quando a mensagem não tem assunto.
pub const NO_SUBJECT: &str = "(sem assunto)";

fn is_match(message: &Message, query: &str) -> bool {
    [&message.from.name, &message.from.address, &message.subject, &message.preview, &message.body]
        .iter()
        .any(|field| normalize_text(field).contains(query))
}

/// Mensagens que têm a busca no remetente, no assunto ou no corpo (sem
/// diferenciar acento e maiúsculas), a mais nova primeiro.
pub fn search_rows(messages: &[Message], query: &str, clock: Clock) -> Vec<Row> {
    let query = normalize_text(query.trim());
    if query.is_empty() {
        return Vec::new();
    }
    single_rows(messages.iter().filter(|m| is_match(m, &query)), clock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::Address;
    use crate::message::Attachment;

    const CLOCK: Clock = Clock { now: 1_796_396_400, offset: -3 * 3600 };

    fn message(uid: u32, from: &str, subject: &str, date: i64) -> Message {
        Message {
            uid,
            from: Address::new(from, &format!("{}@x.com", from.to_lowercase())),
            subject: subject.to_string(),
            preview: format!("prévia {uid}"),
            date,
            seen: true,
            ..Message::default()
        }
    }

    fn sample() -> Vec<Message> {
        let mut unread = message(1, "Ana", "Reunião", 1_796_385_540);
        unread.seen = false;
        let mut flagged = message(2, "Bruno", "Pedido", 1_796_351_400);
        flagged.flagged = true;
        flagged.attachments = vec![Attachment { name: "a.pdf".into(), size: 1, mime: String::new() }];
        let mut urgent = message(3, "Carla", "RE: Reunião", 1_796_390_000);
        urgent.urgent = true;
        vec![unread, flagged, urgent]
    }

    fn uids(rows: &[Row]) -> Vec<u32> {
        rows.iter().map(|r| r.uid).collect()
    }

    #[test]
    fn all_is_newest_first() {
        let rows = build_rows(&sample(), Filter::All, false, CLOCK);
        assert_eq!(uids(&rows), vec![3, 1, 2]);
        let first = &rows[0];
        assert_eq!(first.sender, "Carla");
        assert_eq!(first.subject, "RE: Reunião");
        assert_eq!(first.preview, "prévia 3");
        assert_eq!(first.time, "10:13");
        assert_eq!(first.count, 1);
        assert_eq!(first.uids, vec![3]);
        assert_eq!(rows[2].time, "qui");
        assert!(rows[2].attachment);
    }

    #[test]
    fn filters_pick_their_messages() {
        let all = sample();
        assert_eq!(uids(&build_rows(&all, Filter::Unread, false, CLOCK)), vec![1]);
        assert_eq!(uids(&build_rows(&all, Filter::Flagged, false, CLOCK)), vec![2]);
        assert_eq!(uids(&build_rows(&all, Filter::Urgent, false, CLOCK)), vec![3]);
    }

    #[test]
    fn grouped_rows_join_the_conversation() {
        let rows = build_rows(&sample(), Filter::All, true, CLOCK);
        assert_eq!(uids(&rows), vec![3, 2]);
        let reuniao = &rows[0];
        assert_eq!(reuniao.uids, vec![3, 1]);
        assert_eq!(reuniao.count, 2);
        // Uma não lida na conversa: a conversa aparece como não lida.
        assert!(reuniao.unread);
        assert!(reuniao.urgent);
    }

    #[test]
    fn grouped_filter_keeps_conversations_with_a_match() {
        let rows = build_rows(&sample(), Filter::Unread, true, CLOCK);
        assert_eq!(uids(&rows), vec![3]);
        assert_eq!(rows[0].uids, vec![3, 1]);
    }

    #[test]
    fn sender_falls_back_to_the_address_and_subject_to_a_placeholder() {
        let m = Message { uid: 9, from: Address::new("", "x@y.com"), date: 1, ..Message::default() };
        let rows = build_rows(&[m], Filter::All, false, CLOCK);
        assert_eq!(rows[0].sender, "x@y.com");
        assert_eq!(rows[0].subject, "(sem assunto)");
    }

    #[test]
    fn search_ignores_accents_and_case() {
        let all = sample();
        assert_eq!(uids(&search_rows(&all, "REUNIAO", CLOCK)), vec![3, 1]);
        assert_eq!(uids(&search_rows(&all, "bruno", CLOCK)), vec![2]);
        assert_eq!(uids(&search_rows(&all, "prévia 1", CLOCK)), vec![1]);
        assert!(search_rows(&all, "  ", CLOCK).is_empty());
    }
}
