//! Uma mensagem como o app guarda e mostra: remetente, destinatários,
//! assunto, data, corpo em texto, anexos e marcas. `parse_message` lê o
//! RFC 822 cru que vem do servidor (multipart, quoted-printable, base64,
//! charsets) com o mail-parser.

use mail_parser::{HeaderValue, MessageParser, MessagePart, MimeHeaders, PartType};
use serde::{Deserialize, Serialize};

use crate::address::Address;
use crate::html::html_to_text;
use crate::text::{collapse_whitespace, truncate_chars};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub size: usize,
    #[serde(default)]
    pub mime: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Message {
    pub uid: u32,
    pub message_id: String,
    pub in_reply_to: String,
    pub references: Vec<String>,
    pub from: Address,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub reply_to: Vec<Address>,
    pub subject: String,
    /// Segundos desde 1970 (UTC).
    pub date: i64,
    /// A primeira linha do corpo, para a lista.
    pub preview: String,
    pub body: String,
    pub attachments: Vec<Attachment>,
    pub seen: bool,
    pub flagged: bool,
    /// Alta prioridade (X-Priority 1 ou 2, Importance: high).
    pub urgent: bool,
}

/// Tamanho da prévia na lista.
const PREVIEW_CHARS: usize = 140;

/// A prévia: o corpo sem as linhas citadas ("> ..."), numa linha só.
pub fn build_preview(body: &str) -> String {
    let lines: Vec<&str> = body.lines().filter(|line| !line.trim_start().starts_with('>')).collect();
    truncate_chars(&collapse_whitespace(&lines.join(" ")), PREVIEW_CHARS)
}

fn build_addresses(value: Option<&mail_parser::Address>) -> Vec<Address> {
    let Some(value) = value else { return Vec::new() };
    value.iter().map(|a| Address::new(a.name().unwrap_or_default(), a.address().unwrap_or_default())).collect()
}

/// Message-IDs de In-Reply-To e References, sem <>.
fn read_ids(value: &HeaderValue) -> Vec<String> {
    let clean = |id: &str| id.trim().trim_matches(['<', '>']).to_string();
    match value {
        HeaderValue::Text(id) => vec![clean(id)],
        HeaderValue::TextList(ids) => ids.iter().map(|id| clean(id)).collect(),
        _ => Vec::new(),
    }
}

/// X-Priority 1 ou 2, Importance: high ou Priority: urgent.
fn is_urgent(message: &mail_parser::Message) -> bool {
    let raw = |name: &str| message.header_raw(name).map(|v| v.trim().to_ascii_lowercase()).unwrap_or_default();
    let x_priority = raw("X-Priority");
    x_priority.starts_with('1')
        || x_priority.starts_with('2')
        || raw("Importance") == "high"
        || raw("Priority") == "urgent"
}

/// O corpo em texto: a parte text/plain, ou o HTML convertido.
fn read_body(message: &mail_parser::Message) -> String {
    let part = message.text_part(0).or_else(|| message.html_part(0));
    match part.map(|p| &p.body) {
        Some(PartType::Text(text)) => text.replace("\r\n", "\n"),
        Some(PartType::Html(html)) => html_to_text(html),
        _ => String::new(),
    }
}

fn build_attachment(part: &MessagePart) -> Option<Attachment> {
    let name = part.attachment_name()?.trim().to_string();
    let mime = part
        .content_type()
        .map(|ct| format!("{}/{}", ct.ctype(), ct.subtype().unwrap_or_default()))
        .unwrap_or_default();
    (!name.is_empty()).then(|| Attachment { name, size: part.len(), mime })
}

/// Lê uma mensagem crua. `None` se não der para ler nada.
pub fn parse_message(raw: &[u8]) -> Option<Message> {
    let parsed = MessageParser::default().parse(raw)?;
    let body = read_body(&parsed);
    let in_reply_to = read_ids(parsed.in_reply_to()).into_iter().next().unwrap_or_default();
    Some(Message {
        message_id: parsed.message_id().unwrap_or_default().to_string(),
        in_reply_to,
        references: read_ids(parsed.references()),
        from: build_addresses(parsed.from()).into_iter().next().unwrap_or_default(),
        to: build_addresses(parsed.to()),
        cc: build_addresses(parsed.cc()),
        reply_to: build_addresses(parsed.reply_to()),
        subject: parsed.subject().unwrap_or_default().trim().to_string(),
        date: parsed.date().map_or(0, |d| d.to_timestamp()),
        preview: build_preview(&body),
        attachments: parsed.attachments().filter_map(build_attachment).collect(),
        urgent: is_urgent(&parsed),
        body,
        ..Message::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN_QP_LATIN1: &str = "From: =?UTF-8?Q?Ana_Ribeiro?= <ana@exemplo.com.br>\r\n\
To: Mateus <mateus@exemplo.com>, bruno@exemplo.com\r\n\
Cc: Carla <carla@exemplo.com>\r\n\
Subject: =?ISO-8859-1?Q?Reuni=E3o_de_amanh=E3?=\r\n\
Date: Fri, 04 Dec 2026 09:12:00 -0300\r\n\
Message-ID: <abc123@exemplo.com.br>\r\n\
MIME-Version: 1.0\r\n\
Content-Type: text/plain; charset=ISO-8859-1\r\n\
Content-Transfer-Encoding: quoted-printable\r\n\
\r\n\
Ol=E1, pessoal!\r\n\
A reuni=E3o =E9 =E0s 10h.\r\n";

    const ALTERNATIVE: &str = "From: loja@exemplo.com\r\n\
To: mateus@exemplo.com\r\n\
Subject: Seu pedido\r\n\
Date: Thu, 03 Dec 2026 18:00:00 +0000\r\n\
In-Reply-To: <pedido-1@exemplo.com>\r\n\
References: <inicio@exemplo.com> <pedido-1@exemplo.com>\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/alternative; boundary=\"b1\"\r\n\
\r\n\
--b1\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
Pedido enviado.\r\n\
--b1\r\n\
Content-Type: text/html; charset=utf-8\r\n\
\r\n\
<p>Pedido <b>enviado</b>.</p>\r\n\
--b1--\r\n";

    const HTML_WITH_ATTACHMENT: &str = "From: \"RH\" <rh@exemplo.com>\r\n\
To: mateus@exemplo.com\r\n\
Subject: Holerite\r\n\
Date: Wed, 02 Dec 2026 12:00:00 +0000\r\n\
X-Priority: 1 (Highest)\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=\"m1\"\r\n\
\r\n\
--m1\r\n\
Content-Type: text/html; charset=windows-1252\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
PHA+U2VndWUgbyBob2xlcml0ZSBkZSBub3ZlbWJyby48L3A+PHA+QXRlbmNpb3NhbWVudGUsIFJI\r\n\
PC9wPg==\r\n\
--m1\r\n\
Content-Type: application/pdf; name=\"holerite.pdf\"\r\n\
Content-Disposition: attachment; filename=\"holerite.pdf\"\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
JVBERi0xLjQK\r\n\
--m1--\r\n";

    const WINDOWS_1252: &[u8] = b"From: a@x.com\r\n\
Subject: Pre\xe7o\r\n\
Content-Type: text/plain; charset=windows-1252\r\n\
Content-Transfer-Encoding: 8bit\r\n\
\r\n\
Promo\xe7\xe3o \x96 s\xf3 hoje\r\n";

    #[test]
    fn reads_headers_and_encoded_words() {
        let m = parse_message(PLAIN_QP_LATIN1.as_bytes()).unwrap();
        assert_eq!(m.from, Address::new("Ana Ribeiro", "ana@exemplo.com.br"));
        assert_eq!(m.to, vec![Address::new("Mateus", "mateus@exemplo.com"), Address::new("", "bruno@exemplo.com")]);
        assert_eq!(m.cc, vec![Address::new("Carla", "carla@exemplo.com")]);
        assert_eq!(m.subject, "Reunião de amanhã");
        assert_eq!(m.message_id, "abc123@exemplo.com.br");
        // 2026-12-04 12:12:00 UTC
        assert_eq!(m.date, 1_796_386_320);
    }

    #[test]
    fn decodes_quoted_printable_in_latin1() {
        let m = parse_message(PLAIN_QP_LATIN1.as_bytes()).unwrap();
        assert_eq!(m.body.trim_end(), "Olá, pessoal!\nA reunião é às 10h.");
        assert_eq!(m.preview, "Olá, pessoal! A reunião é às 10h.");
        assert!(!m.urgent);
    }

    #[test]
    fn alternative_prefers_the_plain_text() {
        let m = parse_message(ALTERNATIVE.as_bytes()).unwrap();
        assert_eq!(m.body.trim(), "Pedido enviado.");
        assert_eq!(m.from, Address::new("", "loja@exemplo.com"));
        assert_eq!(m.in_reply_to, "pedido-1@exemplo.com");
        assert_eq!(m.references, vec!["inicio@exemplo.com".to_string(), "pedido-1@exemplo.com".to_string()]);
        assert!(m.attachments.is_empty());
    }

    #[test]
    fn html_only_is_converted_and_attachments_listed() {
        let m = parse_message(HTML_WITH_ATTACHMENT.as_bytes()).unwrap();
        assert_eq!(m.body, "Segue o holerite de novembro.\n\nAtenciosamente, RH");
        assert_eq!(
            m.attachments,
            vec![Attachment { name: "holerite.pdf".into(), size: 9, mime: "application/pdf".into() }]
        );
        assert_eq!(m.from.name, "RH");
        assert!(m.urgent);
    }

    #[test]
    fn decodes_windows_1252() {
        let m = parse_message(WINDOWS_1252).unwrap();
        assert_eq!(m.body.trim_end(), "Promoção – só hoje");
    }

    #[test]
    fn importance_high_is_urgent() {
        let raw = "From: a@x.com\r\nSubject: x\r\nImportance: High\r\n\r\ncorpo\r\n";
        assert!(parse_message(raw.as_bytes()).unwrap().urgent);
        let low = "From: a@x.com\r\nSubject: x\r\nX-Priority: 3\r\n\r\ncorpo\r\n";
        assert!(!parse_message(low.as_bytes()).unwrap().urgent);
    }

    #[test]
    fn missing_headers_are_empty() {
        let m = parse_message("\r\nsó o corpo\r\n".as_bytes()).unwrap();
        assert_eq!(m.subject, "");
        assert_eq!(m.from, Address::default());
        assert_eq!(m.date, 0);
    }

    #[test]
    fn preview_skips_quotes_and_is_short() {
        let body = "Combinado!\n\nEm sex., Ana escreveu:\n> texto antigo\n> mais\n";
        assert_eq!(build_preview(body), "Combinado! Em sex., Ana escreveu:");
        let long = "a".repeat(500);
        assert_eq!(build_preview(&long).chars().count(), PREVIEW_CHARS);
    }
}
