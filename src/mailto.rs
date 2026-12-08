//! Links `mailto:` (RFC 6068), como o app Pessoas abre com `xdg-open`:
//! destinatários, cc, bcc, assunto, corpo e anexos (`attach=`, para outros
//! apps compartilharem arquivos) viram um rascunho.

use crate::draft::Draft;
use crate::text::percent_decode;

const SCHEME: &str = "mailto:";

/// O rascunho de um `mailto:`. `None` se não for um `mailto:`.
pub fn parse_mailto(url: &str) -> Option<Draft> {
    let url = url.trim();
    let is_mailto = url.get(..SCHEME.len()).is_some_and(|s| s.eq_ignore_ascii_case(SCHEME));
    if !is_mailto {
        return None;
    }
    let (path, query) = url[SCHEME.len()..].split_once('?').unwrap_or((&url[SCHEME.len()..], ""));
    let mut draft = Draft::default();
    let mut to: Vec<String> = split_addresses(path);
    for (key, value) in query.split('&').filter_map(|pair| pair.split_once('=')) {
        apply_field(&mut draft, &mut to, &key.to_ascii_lowercase(), &percent_decode(value));
    }
    draft.to = to.join("; ");
    Some(draft)
}

fn split_addresses(text: &str) -> Vec<String> {
    percent_decode(text).split(',').map(str::trim).filter(|a| !a.is_empty()).map(String::from).collect()
}

/// Um campo da consulta ("subject=...") no rascunho. Campos desconhecidos
/// são ignorados.
fn apply_field(draft: &mut Draft, to: &mut Vec<String>, key: &str, value: &str) {
    let join = |list: &str| split_addresses(list).join("; ");
    match key {
        "to" => to.extend(split_addresses(value)),
        "cc" => draft.cc = join(value),
        "bcc" => draft.bcc = join(value),
        "subject" => draft.subject = value.to_string(),
        "body" => draft.body = value.replace("\r\n", "\n"),
        "in-reply-to" => draft.in_reply_to = value.trim().trim_matches(['<', '>']).to_string(),
        // A file another app shares (Fotos: "compartilhar"), a path or file:// URL.
        "attach" | "attachment" => draft.attachments.push(value.trim_start_matches("file://").to_string()),
        _ => {}
    }
}

/// O primeiro argumento que é um `mailto:` (o app aceita
/// `mosaic-mail mailto:...`).
pub fn find_mailto_arg<I: IntoIterator<Item = String>>(args: I) -> Option<String> {
    args.into_iter().find(|a| a.get(..SCHEME.len()).is_some_and(|s| s.eq_ignore_ascii_case(SCHEME)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachments_from_other_apps() {
        let draft = parse_mailto("mailto:?attach=%2Fhome%2Fana%2FImagens%2Fpraia.jpg&attachment=file%3A%2F%2F%2Ftmp%2Fa%20b.png").unwrap();
        assert_eq!(draft.attachments, vec!["/home/ana/Imagens/praia.jpg".to_string(), "/tmp/a b.png".to_string()]);
        assert_eq!(draft.to, "");
    }

    #[test]
    fn plain_address() {
        let draft = parse_mailto("mailto:ana@x.com").unwrap();
        assert_eq!(draft.to, "ana@x.com");
        assert_eq!(draft.subject, "");
    }

    #[test]
    fn several_addresses_and_fields() {
        let draft =
            parse_mailto("MAILTO:ana@x.com,bruno@y.com?cc=carla@z.com&bcc=d@w.com&subject=Ol%C3%A1%20a%20todos&body=linha%201%0D%0Alinha+2")
                .unwrap();
        assert_eq!(draft.to, "ana@x.com; bruno@y.com");
        assert_eq!(draft.cc, "carla@z.com");
        assert_eq!(draft.bcc, "d@w.com");
        assert_eq!(draft.subject, "Olá a todos");
        assert_eq!(draft.body, "linha 1\nlinha+2");
    }

    #[test]
    fn to_in_the_query_and_no_path() {
        let draft = parse_mailto("mailto:?to=ana@x.com&subject=Ana%20Ribeiro&body=celular%3A%2099").unwrap();
        assert_eq!(draft.to, "ana@x.com");
        assert_eq!(draft.subject, "Ana Ribeiro");
        assert_eq!(draft.body, "celular: 99");
    }

    #[test]
    fn path_and_query_to_are_joined() {
        assert_eq!(parse_mailto("mailto:a@x.com?to=b@y.com").unwrap().to, "a@x.com; b@y.com");
    }

    #[test]
    fn encoded_at_and_unknown_keys() {
        let draft = parse_mailto("mailto:ana%40x.com?x-foo=1&Subject=Oi").unwrap();
        assert_eq!(draft.to, "ana@x.com");
        assert_eq!(draft.subject, "Oi");
    }

    #[test]
    fn not_a_mailto() {
        assert_eq!(parse_mailto("https://x.com"), None);
        assert_eq!(parse_mailto("ana@x.com"), None);
    }

    #[test]
    fn find_mailto_arg_skips_options() {
        let args = ["mosaic-mail", "--screenshots=x", "mailto:a@x.com"].map(String::from);
        assert_eq!(find_mailto_arg(args), Some("mailto:a@x.com".to_string()));
        assert_eq!(find_mailto_arg(["mosaic-mail".to_string()]), None);
    }
}
