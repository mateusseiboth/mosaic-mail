//! O rascunho da tela Escrever e as respostas: "Re:"/"Fwd:" no assunto,
//! os destinatários de responder / responder a todos / encaminhar e o
//! texto citado.

use serde::{Deserialize, Serialize};

use crate::address::{Address, format_address, format_recipients};
use crate::conversation::strip_subject_prefixes;
use crate::date::format_full_date;
use crate::message::Message;

/// O que a tela Escrever mostra e devolve. Destinatários em texto,
/// separados por "; ".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    /// Message-ID respondido, sem <>.
    pub in_reply_to: String,
    /// Message-IDs da conversa, sem <>.
    pub references: Vec<String>,
    /// Caminhos dos arquivos anexados.
    pub attachments: Vec<String>,
    pub urgent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplyMode {
    Reply,
    ReplyAll,
    Forward,
}

impl ReplyMode {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "reply" => Some(ReplyMode::Reply),
            "reply_all" => Some(ReplyMode::ReplyAll),
            "forward" => Some(ReplyMode::Forward),
            _ => None,
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            ReplyMode::Reply | ReplyMode::ReplyAll => "Re: ",
            ReplyMode::Forward => "Fwd: ",
        }
    }
}

/// "Re: assunto" ou "Fwd: assunto", sem acumular prefixos.
pub fn reply_subject(subject: &str, mode: ReplyMode) -> String {
    format!("{}{}", mode.prefix(), strip_subject_prefixes(subject))
}

fn quote_line(line: &str) -> String {
    match line.is_empty() {
        true => ">".to_string(),
        false => format!("> {line}"),
    }
}

/// O texto original com "> " na frente de cada linha.
pub fn quote_body(body: &str) -> String {
    body.trim_end().lines().map(|line| quote_line(line.trim_end_matches('\r'))).collect::<Vec<_>>().join("\n")
}

/// Quem responde e como a data aparece na citação.
pub struct ReplyContext<'a> {
    pub own_address: &'a str,
    pub signature: &'a str,
    pub offset: i32,
}

/// O rascunho de uma resposta ou encaminhamento.
pub fn build_reply(message: &Message, mode: ReplyMode, context: &ReplyContext) -> Draft {
    let (to, cc) = build_recipients(message, mode, context.own_address);
    let quoted = match mode {
        ReplyMode::Forward => build_forward_block(message, context.offset),
        ReplyMode::Reply | ReplyMode::ReplyAll => build_quote_block(message, context.offset),
    };
    let signature = context.signature.trim();
    let body = match signature.is_empty() {
        true => format!("\n\n{quoted}"),
        false => format!("\n\n{signature}\n\n{quoted}"),
    };
    let threaded = mode != ReplyMode::Forward && !message.message_id.is_empty();
    Draft {
        to: format_recipients(&to),
        cc: format_recipients(&cc),
        subject: reply_subject(&message.subject, mode),
        body,
        in_reply_to: if threaded { message.message_id.clone() } else { String::new() },
        references: if threaded { build_references(message) } else { Vec::new() },
        ..Draft::default()
    }
}

/// Para quem vai a resposta: quem mandou (ou o Reply-To); para todos,
/// também os outros destinatários, sem eu mesmo e sem repetir.
fn build_recipients(message: &Message, mode: ReplyMode, own: &str) -> (Vec<Address>, Vec<Address>) {
    let sender = match message.reply_to.is_empty() {
        true => vec![message.from.clone()],
        false => message.reply_to.clone(),
    };
    match mode {
        ReplyMode::Forward => (Vec::new(), Vec::new()),
        ReplyMode::Reply => (sender, Vec::new()),
        ReplyMode::ReplyAll => {
            let to = without_duplicates(sender.into_iter().chain(message.to.iter().cloned()), own, &[]);
            let cc = without_duplicates(message.cc.iter().cloned(), own, &to);
            (to, cc)
        }
    }
}

fn without_duplicates(addresses: impl Iterator<Item = Address>, own: &str, already: &[Address]) -> Vec<Address> {
    let mut out: Vec<Address> = Vec::new();
    for address in addresses {
        let repeated = out.iter().chain(already).any(|a| a.is_same(&address.address));
        if address.is_same(own) || repeated || address.address.is_empty() {
            continue;
        }
        out.push(address);
    }
    out
}

fn build_references(message: &Message) -> Vec<String> {
    let mut references = message.references.clone();
    if !references.contains(&message.message_id) {
        references.push(message.message_id.clone());
    }
    references
}

fn build_quote_block(message: &Message, offset: i32) -> String {
    format!(
        "Em {}, {} escreveu:\n{}",
        format_full_date(message.date, offset),
        format_address(&message.from),
        quote_body(&message.body)
    )
}

fn build_forward_block(message: &Message, offset: i32) -> String {
    let cc_line = match message.cc.is_empty() {
        true => String::new(),
        false => format!("Cc: {}\n", format_recipients(&message.cc)),
    };
    format!(
        "---------- Mensagem encaminhada ----------\nDe: {}\nData: {}\nAssunto: {}\nPara: {}\n{cc_line}\n{}",
        format_address(&message.from),
        format_full_date(message.date, offset),
        message.subject,
        format_recipients(&message.to),
        message.body.trim_end()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRT: i32 = -3 * 3600;

    fn original() -> Message {
        Message {
            message_id: "m2@x.com".into(),
            references: vec!["m1@x.com".into()],
            from: Address::new("Ana Ribeiro", "ana@x.com"),
            to: vec![Address::new("Mateus", "eu@meu.com"), Address::new("", "bruno@x.com")],
            cc: vec![Address::new("Carla", "carla@x.com"), Address::new("", "EU@meu.com")],
            subject: "Reunião".into(),
            date: 1_796_385_540,
            body: "Oi!\n\nÀs 10h.".into(),
            ..Message::default()
        }
    }

    fn context() -> ReplyContext<'static> {
        ReplyContext { own_address: "eu@meu.com", signature: "", offset: BRT }
    }

    #[test]
    fn reply_mode_parse() {
        assert_eq!(ReplyMode::parse("reply"), Some(ReplyMode::Reply));
        assert_eq!(ReplyMode::parse("reply_all"), Some(ReplyMode::ReplyAll));
        assert_eq!(ReplyMode::parse("forward"), Some(ReplyMode::Forward));
        assert_eq!(ReplyMode::parse("x"), None);
    }

    #[test]
    fn reply_subject_adds_one_prefix() {
        assert_eq!(reply_subject("Reunião", ReplyMode::Reply), "Re: Reunião");
        assert_eq!(reply_subject("RE: Reunião", ReplyMode::ReplyAll), "Re: Reunião");
        assert_eq!(reply_subject("Res: Fwd: Reunião", ReplyMode::Forward), "Fwd: Reunião");
        assert_eq!(reply_subject("", ReplyMode::Reply), "Re: ");
    }

    #[test]
    fn quote_body_prefixes_every_line() {
        assert_eq!(quote_body("um\n\ndois\n"), "> um\n>\n> dois");
        assert_eq!(quote_body("a\r\nb"), "> a\n> b");
    }

    #[test]
    fn reply_goes_to_the_sender_and_quotes() {
        let draft = build_reply(&original(), ReplyMode::Reply, &context());
        assert_eq!(draft.to, "Ana Ribeiro <ana@x.com>");
        assert_eq!(draft.cc, "");
        assert_eq!(draft.subject, "Re: Reunião");
        assert_eq!(draft.in_reply_to, "m2@x.com");
        assert_eq!(draft.references, vec!["m1@x.com".to_string(), "m2@x.com".to_string()]);
        assert_eq!(
            draft.body,
            "\n\nEm sexta-feira, 4 de dezembro de 2026 08:59, Ana Ribeiro <ana@x.com> escreveu:\n> Oi!\n>\n> Às 10h."
        );
    }

    #[test]
    fn reply_uses_reply_to_when_present() {
        let mut m = original();
        m.reply_to = vec![Address::new("Lista", "lista@x.com")];
        assert_eq!(build_reply(&m, ReplyMode::Reply, &context()).to, "Lista <lista@x.com>");
    }

    #[test]
    fn reply_all_keeps_everyone_but_me() {
        let draft = build_reply(&original(), ReplyMode::ReplyAll, &context());
        assert_eq!(draft.to, "Ana Ribeiro <ana@x.com>; bruno@x.com");
        assert_eq!(draft.cc, "Carla <carla@x.com>");
    }

    #[test]
    fn forward_has_no_recipients_and_the_header_block() {
        let draft = build_reply(&original(), ReplyMode::Forward, &context());
        assert_eq!(draft.to, "");
        assert_eq!(draft.subject, "Fwd: Reunião");
        assert_eq!(draft.in_reply_to, "");
        assert_eq!(
            draft.body,
            "\n\n---------- Mensagem encaminhada ----------\n\
De: Ana Ribeiro <ana@x.com>\n\
Data: sexta-feira, 4 de dezembro de 2026 08:59\n\
Assunto: Reunião\n\
Para: Mateus <eu@meu.com>; bruno@x.com\n\
Cc: Carla <carla@x.com>; EU@meu.com\n\n\
Oi!\n\nÀs 10h."
        );
    }

    #[test]
    fn signature_goes_before_the_quote() {
        let ctx = ReplyContext { signature: "Enviado do meu celular", ..context() };
        let draft = build_reply(&original(), ReplyMode::Reply, &ctx);
        assert!(draft.body.starts_with("\n\nEnviado do meu celular\n\nEm sexta-feira"));
    }

    #[test]
    fn draft_round_trips_as_json() {
        let draft = Draft { to: "a@x.com".into(), urgent: true, ..Draft::default() };
        let text = serde_json::to_string(&draft).unwrap();
        assert_eq!(serde_json::from_str::<Draft>(&text).unwrap(), draft);
        assert_eq!(serde_json::from_str::<Draft>("{\"to\":\"b@y.com\"}").unwrap().to, "b@y.com");
    }
}
