//! O texto da notificação de email novo.

use crate::listing::NO_SUBJECT;
use crate::message::Message;

/// Quantos nomes aparecem antes do "e outros".
const MAX_NAMES: usize = 3;

/// Título e corpo da notificação. Uma mensagem: o remetente e o assunto;
/// várias: quantas e de quem (até três nomes).
pub fn build_alert(fresh: &[&Message]) -> Option<(String, String)> {
    match fresh {
        [] => None,
        [one] => Some((one.from.label().to_string(), subject_of(one))),
        many => Some((format!("{} novos emails", many.len()), build_senders(many))),
    }
}

fn subject_of(message: &Message) -> String {
    match message.subject.trim() {
        "" => NO_SUBJECT.to_string(),
        subject => subject.to_string(),
    }
}

/// "Ana, Bruno" ou "Ana, Bruno, Carla e outros", sem repetir.
fn build_senders(messages: &[&Message]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for name in messages.iter().map(|m| m.from.label()) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let shown = names[..names.len().min(MAX_NAMES)].join(", ");
    match names.len() > MAX_NAMES {
        true => format!("{shown} e outros"),
        false => shown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::Address;

    fn message(from: &str, subject: &str) -> Message {
        Message { from: Address::new(from, "x@y.com"), subject: subject.to_string(), ..Message::default() }
    }

    #[test]
    fn nothing_new_no_alert() {
        assert_eq!(build_alert(&[]), None);
    }

    #[test]
    fn one_message_shows_sender_and_subject() {
        let m = message("Ana Ribeiro", "Reunião");
        assert_eq!(build_alert(&[&m]), Some(("Ana Ribeiro".to_string(), "Reunião".to_string())));
        let no_subject = message("", "");
        assert_eq!(build_alert(&[&no_subject]), Some(("x@y.com".to_string(), "(sem assunto)".to_string())));
    }

    #[test]
    fn several_messages_are_counted() {
        let (a, b, c, d) = (message("Ana", "1"), message("Bruno", "2"), message("Ana", "3"), message("Carla", "4"));
        assert_eq!(build_alert(&[&a, &b]), Some(("2 novos emails".to_string(), "Ana, Bruno".to_string())));
        let e = message("Dora", "5");
        assert_eq!(
            build_alert(&[&a, &b, &c, &d, &e]),
            Some(("5 novos emails".to_string(), "Ana, Bruno, Carla e outros".to_string()))
        );
    }
}
