//! A mensagem que sai: o rascunho conferido vira um `lettre::Message`
//! (texto puro em UTF-8, anexos, resposta encadeada, prioridade alta).

use lettre::message::header::{ContentType, HeaderName, HeaderValue};
use lettre::message::{Attachment as MimeAttachment, Mailbox, MultiPart, SinglePart};

use crate::address::{Address, parse_recipients};
use crate::draft::Draft;

/// Um arquivo anexado, já lido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutgoingError {
    NoRecipients,
    /// O pedaço que não é um endereço.
    InvalidRecipient(String),
    Build,
}

impl OutgoingError {
    /// O texto para a tela.
    pub fn message(&self) -> String {
        match self {
            OutgoingError::NoRecipients => "Adicione pelo menos um destinatário.".to_string(),
            OutgoingError::InvalidRecipient(text) => format!("Confira o endereço \"{text}\"."),
            OutgoingError::Build => "Não foi possível preparar a mensagem.".to_string(),
        }
    }
}

/// O tipo MIME pela extensão; o resto é application/octet-stream.
pub fn mime_for(name: &str) -> &'static str {
    let extension = name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()).unwrap_or_default();
    match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "zip" => "application/zip",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "odt" => "application/vnd.oasis.opendocument.text",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn build_mailbox(address: &Address) -> Result<Mailbox, OutgoingError> {
    let parsed = address.address.parse().map_err(|_| OutgoingError::InvalidRecipient(address.address.clone()))?;
    let name = (!address.name.is_empty()).then(|| address.name.clone());
    Ok(Mailbox::new(name, parsed))
}

fn read_list(text: &str) -> Result<Vec<Mailbox>, OutgoingError> {
    let addresses = parse_recipients(text).map_err(OutgoingError::InvalidRecipient)?;
    addresses.iter().map(build_mailbox).collect()
}

fn angled(id: &str) -> String {
    format!("<{}>", id.trim().trim_matches(['<', '>']))
}

fn raw_header(name: &'static str, value: &str) -> HeaderValue {
    HeaderValue::new(HeaderName::new_from_ascii_str(name), value.to_string())
}

/// Cabeçalhos: remetente, destinatários, assunto, encadeamento e prioridade.
fn build_headers(draft: &Draft, from: &Address) -> Result<lettre::message::MessageBuilder, OutgoingError> {
    let (to, cc, bcc) = (read_list(&draft.to)?, read_list(&draft.cc)?, read_list(&draft.bcc)?);
    if to.is_empty() && cc.is_empty() && bcc.is_empty() {
        return Err(OutgoingError::NoRecipients);
    }
    let mut builder = lettre::Message::builder().from(build_mailbox(from)?).subject(draft.subject.trim()).date_now();
    builder = to.into_iter().fold(builder, |b, m| b.to(m));
    builder = cc.into_iter().fold(builder, |b, m| b.cc(m));
    builder = bcc.into_iter().fold(builder, |b, m| b.bcc(m));
    if !draft.in_reply_to.trim().is_empty() {
        builder = builder.in_reply_to(angled(&draft.in_reply_to));
    }
    if !draft.references.is_empty() {
        builder = builder.references(draft.references.iter().map(|id| angled(id)).collect::<Vec<_>>().join(" "));
    }
    if draft.urgent {
        builder =
            builder.raw_header(raw_header("X-Priority", "1 (Highest)")).raw_header(raw_header("Importance", "high"));
    }
    Ok(builder)
}

fn build_file_part(file: OutgoingFile) -> SinglePart {
    let content_type = ContentType::parse(mime_for(&file.name)).unwrap_or(ContentType::TEXT_PLAIN);
    MimeAttachment::new(file.name).body(file.bytes, content_type)
}

/// O `lettre::Message` pronto para o SMTP.
pub fn build_outgoing(
    draft: &Draft,
    from: &Address,
    files: Vec<OutgoingFile>,
) -> Result<lettre::Message, OutgoingError> {
    let builder = build_headers(draft, from)?;
    let text = SinglePart::plain(draft.body.replace("\r\n", "\n"));
    let built = match files.is_empty() {
        true => builder.singlepart(text),
        false => builder.multipart(
            files.into_iter().fold(MultiPart::mixed().singlepart(text), |m, f| m.singlepart(build_file_part(f))),
        ),
    };
    built.map_err(|_| OutgoingError::Build)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formatted(message: &lettre::Message) -> String {
        String::from_utf8_lossy(&message.formatted()).into_owned()
    }

    fn draft() -> Draft {
        Draft {
            to: "Ana Ribeiro <ana@x.com>; bruno@y.com".into(),
            cc: "carla@z.com".into(),
            bcc: "oculto@w.com".into(),
            subject: "Reunião".into(),
            body: "Oi!\nAté amanhã.".into(),
            ..Draft::default()
        }
    }

    fn me() -> Address {
        Address::new("Mateus", "eu@meu.com")
    }

    #[test]
    fn builds_headers_and_envelope() {
        let message = build_outgoing(&draft(), &me(), vec![]).unwrap();
        let text = formatted(&message);
        assert!(text.contains("From: Mateus <eu@meu.com>"), "{text}");
        assert!(
            text.contains("To: \"Ana Ribeiro\" <ana@x.com>, bruno@y.com")
                || text.contains("To: Ana Ribeiro <ana@x.com>, bruno@y.com"),
            "{text}"
        );
        assert!(text.contains("Cc: carla@z.com"), "{text}");
        assert!(!text.contains("oculto@w.com"), "Bcc não vai no cabeçalho");
        assert!(text.contains("Subject: =?utf-8?"), "{text}");
        assert!(text.contains("Content-Type: text/plain; charset=utf-8"), "{text}");
        let recipients: Vec<String> = message.envelope().to().iter().map(ToString::to_string).collect();
        assert_eq!(recipients, vec!["ana@x.com", "bruno@y.com", "carla@z.com", "oculto@w.com"]);
    }

    #[test]
    fn reply_headers_and_priority() {
        let d = Draft {
            in_reply_to: "m2@x.com".into(),
            references: vec!["m1@x.com".into(), "m2@x.com".into()],
            urgent: true,
            ..draft()
        };
        let text = formatted(&build_outgoing(&d, &me(), vec![]).unwrap());
        assert!(text.contains("In-Reply-To: <m2@x.com>"), "{text}");
        assert!(text.contains("References: <m1@x.com> <m2@x.com>"), "{text}");
        assert!(text.contains("X-Priority: 1"), "{text}");
        assert!(text.contains("Importance: high"), "{text}");
    }

    #[test]
    fn attachments_make_a_mixed_message() {
        let files = vec![OutgoingFile { name: "nota.pdf".into(), bytes: b"%PDF-1.4\n".to_vec() }];
        let text = formatted(&build_outgoing(&draft(), &me(), files).unwrap());
        assert!(text.contains("multipart/mixed"), "{text}");
        assert!(text.contains("filename=\"nota.pdf\""), "{text}");
        assert!(text.contains("Content-Type: application/pdf"), "{text}");
    }

    #[test]
    fn refuses_bad_recipients() {
        let empty = Draft { to: " ".into(), cc: String::new(), bcc: String::new(), ..draft() };
        assert_eq!(build_outgoing(&empty, &me(), vec![]).unwrap_err(), OutgoingError::NoRecipients);
        let bad = Draft { to: "ana@x.com; fulano".into(), ..draft() };
        assert_eq!(build_outgoing(&bad, &me(), vec![]).unwrap_err(), OutgoingError::InvalidRecipient("fulano".into()));
    }

    #[test]
    fn only_bcc_is_enough() {
        let d = Draft { to: String::new(), cc: String::new(), ..draft() };
        assert!(build_outgoing(&d, &me(), vec![]).is_ok());
    }

    #[test]
    fn mime_by_extension() {
        assert_eq!(mime_for("Foto.JPG"), "image/jpeg");
        assert_eq!(mime_for("a.pdf"), "application/pdf");
        assert_eq!(mime_for("notas.txt"), "text/plain");
        assert_eq!(mime_for("sem-extensao"), "application/octet-stream");
    }
}
