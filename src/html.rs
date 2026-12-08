//! HTML de email em texto limpo, para ler sem navegador: some o que é
//! código (script, style, comentários), blocos viram quebras de linha,
//! itens de lista ganham "• " e as entidades são decodificadas.

/// Tags cujo conteúdo não é texto para ler.
const SKIPPED: [&str; 6] = ["script", "style", "head", "title", "noscript", "template"];

/// O que uma tag faz com o texto em volta.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    Inline,
    /// Começa linha nova.
    Line,
    /// Deixa uma linha em branco.
    Paragraph,
    /// Quebra forçada (<br>), soma com as outras.
    Newline,
    /// Item de lista: linha nova e "• ".
    Bullet,
    /// Célula de tabela: um espaço.
    Cell,
}

fn effect_of(name: &str) -> Effect {
    match name {
        "br" => Effect::Newline,
        "li" => Effect::Bullet,
        "td" | "th" => Effect::Cell,
        "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "pre" => Effect::Paragraph,
        "div" | "tr" | "ul" | "ol" | "table" | "hr" | "dd" | "dt" | "dl" | "section" | "article" | "header"
        | "footer" | "center" | "address" | "tbody" | "thead" | "tfoot" | "caption" | "form" | "nav" | "main"
        | "aside" => Effect::Line,
        _ => Effect::Inline,
    }
}

/// O texto que vai sendo montado.
#[derive(Default)]
struct Writer {
    out: String,
    pre: bool,
}

impl Writer {
    fn trim_trailing_spaces(&mut self) {
        let kept = self.out.trim_end_matches(' ').len();
        self.out.truncate(kept);
    }

    fn trailing_newlines(&self) -> usize {
        self.out.chars().rev().take_while(|c| *c == '\n').count()
    }

    /// Garante pelo menos `count` quebras no fim (nada no começo do texto).
    fn ensure_breaks(&mut self, count: usize) {
        self.trim_trailing_spaces();
        if self.out.is_empty() {
            return;
        }
        let missing = count.saturating_sub(self.trailing_newlines());
        self.out.push_str(&"\n".repeat(missing));
    }

    fn push_newline(&mut self) {
        self.trim_trailing_spaces();
        self.out.push('\n');
    }

    fn push_space(&mut self) {
        let last = self.out.chars().last();
        if matches!(last, None | Some(' ') | Some('\n')) {
            return;
        }
        self.out.push(' ');
    }

    fn push_text(&mut self, text: &str) {
        let decoded = decode_entities(text);
        if self.pre {
            self.out.push_str(&decoded);
            return;
        }
        for c in decoded.chars() {
            match c.is_whitespace() {
                true => self.push_space(),
                false => self.out.push(c),
            }
        }
    }

    fn apply(&mut self, effect: Effect, closing: bool) {
        match (effect, closing) {
            (Effect::Inline, _) => {}
            (Effect::Line, _) => self.ensure_breaks(1),
            (Effect::Paragraph, _) => self.ensure_breaks(2),
            (Effect::Newline, _) => self.push_newline(),
            (Effect::Bullet, false) => {
                self.ensure_breaks(1);
                self.out.push_str("• ");
            }
            (Effect::Bullet, true) => self.ensure_breaks(1),
            (Effect::Cell, _) => self.push_space(),
        }
    }
}

/// Onde termina a tag que começa em `start` (o índice depois do ">"),
/// pulando ">" entre aspas.
fn find_tag_end(html: &str, start: usize) -> usize {
    let mut quote: Option<char> = None;
    for (i, c) in html[start..].char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            (None, '>') => return start + i + 1,
            _ => {}
        }
    }
    html.len()
}

/// O fim do conteúdo de uma tag pulada (depois do "</nome>").
fn find_skip_end(html: &str, from: usize, name: &str) -> usize {
    let lower = html[from..].to_ascii_lowercase();
    match lower.find(&format!("</{name}")) {
        Some(at) => find_tag_end(html, from + at),
        None => html.len(),
    }
}

/// "<" que abre uma tag de verdade (e não "a < b").
fn is_tag_start(rest: &str) -> bool {
    rest[1..].chars().next().is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'))
}

/// O nome em minúsculas e se é de fechamento: "</P class=x>" → ("p", true).
fn read_tag(tag: &str) -> (String, bool) {
    let inner = tag.trim_start_matches('<');
    let closing = inner.starts_with('/');
    let name: String = inner.trim_start_matches('/').chars().take_while(char::is_ascii_alphanumeric).collect();
    (name.to_ascii_lowercase(), closing)
}

/// No máximo uma linha em branco seguida e sem espaços no fim das linhas.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank_run = 0;
    for line in text.split('\n').map(str::trim_end) {
        blank_run = if line.is_empty() { blank_run + 1 } else { 0 };
        if blank_run > 1 {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim_matches('\n').to_string()
}

/// O texto de um HTML.
pub fn html_to_text(html: &str) -> String {
    let mut writer = Writer::default();
    let mut i = 0;
    while i < html.len() {
        let rest = &html[i..];
        let next_tag = rest.find('<').unwrap_or(rest.len());
        if next_tag > 0 {
            writer.push_text(&rest[..next_tag]);
            i += next_tag;
            continue;
        }
        if rest.starts_with("<!--") {
            i += rest.find("-->").map_or(rest.len(), |end| end + 3);
            continue;
        }
        if !is_tag_start(rest) {
            writer.push_text("<");
            i += 1;
            continue;
        }
        let end = find_tag_end(html, i);
        let (name, closing) = read_tag(&html[i..end]);
        i = end;
        if SKIPPED.contains(&name.as_str()) && !closing {
            i = find_skip_end(html, i, &name);
            continue;
        }
        writer.apply(effect_of(&name), closing);
        if name == "pre" {
            writer.pre = !closing;
        }
    }
    tidy(&writer.out)
}

fn named_entity(name: &str) -> Option<&'static str> {
    let value = match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "aacute" => "á",
        "agrave" => "à",
        "acirc" => "â",
        "atilde" => "ã",
        "auml" => "ä",
        "eacute" => "é",
        "egrave" => "è",
        "ecirc" => "ê",
        "iacute" => "í",
        "oacute" => "ó",
        "ocirc" => "ô",
        "otilde" => "õ",
        "ouml" => "ö",
        "uacute" => "ú",
        "uuml" => "ü",
        "ccedil" => "ç",
        "ntilde" => "ñ",
        "Aacute" => "Á",
        "Agrave" => "À",
        "Acirc" => "Â",
        "Atilde" => "Ã",
        "Eacute" => "É",
        "Ecirc" => "Ê",
        "Iacute" => "Í",
        "Oacute" => "Ó",
        "Ocirc" => "Ô",
        "Otilde" => "Õ",
        "Uacute" => "Ú",
        "Ccedil" => "Ç",
        "ordf" => "ª",
        "ordm" => "º",
        "deg" => "°",
        "ndash" => "–",
        "mdash" => "—",
        "hellip" => "…",
        "laquo" => "«",
        "raquo" => "»",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        "bull" => "•",
        "middot" => "·",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "euro" => "€",
        "zwnj" | "zwj" | "shy" => "",
        _ => return None,
    };
    Some(value)
}

fn numeric_entity(body: &str) -> Option<char> {
    let code = match body.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => body.parse().ok()?,
    };
    char::from_u32(code).map(|c| if c == '\u{a0}' { ' ' } else { c })
}

/// O texto de uma entidade sem "&" e ";" ("amp", "#233", "#x41").
fn decode_entity(body: &str) -> Option<String> {
    match body.strip_prefix('#') {
        Some(number) => numeric_entity(number).map(String::from),
        None => named_entity(body).map(String::from),
    }
}

/// Decodifica as entidades de um trecho de texto ("&amp;" → "&").
pub fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest[1..]
            .find(';')
            .filter(|end| *end <= 10)
            .and_then(|end| decode_entity(&rest[1..=end]).map(|value| (value, end + 2)));
        match decoded {
            Some((value, used)) => {
                out.push_str(&value);
                rest = &rest[used..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_paragraphs_become_lines() {
        let html = "<html><body><p>Oi, Ana!</p><p>Tudo   bem?\n Até logo.</p></body></html>";
        assert_eq!(html_to_text(html), "Oi, Ana!\n\nTudo bem? Até logo.");
    }

    #[test]
    fn br_and_div_break_lines() {
        assert_eq!(html_to_text("um<br>dois<br/>três<div>quatro</div>cinco"), "um\ndois\ntrês\nquatro\ncinco");
    }

    #[test]
    fn script_style_head_and_comments_are_dropped() {
        let html = "<head><title>x</title><style>p{color:red}</style></head><!-- nada --><script>alert(1)</script><p>texto</p>";
        assert_eq!(html_to_text(html), "texto");
    }

    #[test]
    fn list_items_get_bullets() {
        assert_eq!(html_to_text("<ul><li>pão</li><li>leite</li></ul>"), "• pão\n• leite");
    }

    #[test]
    fn entities_are_decoded() {
        assert_eq!(
            html_to_text("<p>Caf&eacute; &amp; p&atilde;o &lt;3 &quot;ok&quot; &#233; &#x41;&nbsp;b</p>"),
            "Café & pão <3 \"ok\" é A b"
        );
    }

    #[test]
    fn unknown_entities_are_kept() {
        assert_eq!(decode_entities("a &foo; b & c"), "a &foo; b & c");
    }

    #[test]
    fn table_cells_are_separated() {
        assert_eq!(html_to_text("<table><tr><td>Total</td><td>R$ 10</td></tr></table>"), "Total R$ 10");
    }

    #[test]
    fn attributes_with_gt_inside_quotes_do_not_leak() {
        assert_eq!(html_to_text("<a href=\"x?a>b\">link</a> fim"), "link fim");
    }

    #[test]
    fn too_many_blank_lines_are_collapsed() {
        assert_eq!(html_to_text("<p>a</p><p></p><p></p><br><br><p>b</p>"), "a\n\nb");
    }

    #[test]
    fn pre_keeps_its_spacing() {
        assert_eq!(html_to_text("<pre>a  b\n  c</pre>"), "a  b\n  c");
    }

    #[test]
    fn uppercase_tags_work() {
        assert_eq!(html_to_text("<P>um</P><BR>dois"), "um\n\ndois");
    }
}
