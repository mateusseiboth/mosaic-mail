//! Texto: comparação sem acento, espaços, cortes e decodificação de URL.

/// A letra base das latinas acentuadas mais comuns. `None`: fica como está.
fn fold_char(c: char) -> Option<&'static str> {
    let folded = match c {
        // Acentos combinantes (texto decomposto): somem.
        '\u{0300}'..='\u{036f}' => "",
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => "a",
        'ç' => "c",
        'é' | 'è' | 'ê' | 'ë' => "e",
        'í' | 'ì' | 'î' | 'ï' => "i",
        'ñ' => "n",
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' => "o",
        'ú' | 'ù' | 'û' | 'ü' => "u",
        'ý' | 'ÿ' => "y",
        'ß' => "ss",
        _ => return None,
    };
    Some(folded)
}

/// Minúsculas e sem acento ("Ágata" → "agata"), para buscar.
pub fn normalize_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match fold_char(c) {
            Some(folded) => out.push_str(folded),
            None => out.push(c),
        }
    }
    out
}

/// Qualquer sequência de espaços, tabs e quebras vira um espaço só.
pub fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// No máximo `max` caracteres (não bytes).
pub fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn hex_value(byte: u8) -> Option<u8> {
    char::from(byte).to_digit(16).and_then(|d| u8::try_from(d).ok())
}

/// Decodifica "%XX" (RFC 3986). O "+" fica como está: num `mailto:` ele é
/// um "+" de verdade. Bytes que não formam UTF-8 viram "�".
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let decoded = (bytes[i] == b'%' && i + 2 < bytes.len())
            .then(|| Some(hex_value(bytes[i + 1])? * 16 + hex_value(bytes[i + 2])?))
            .flatten();
        match decoded {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_text_removes_accents_and_case() {
        assert_eq!(normalize_text("Ágata"), "agata");
        assert_eq!(normalize_text("ÉRICA São João"), "erica sao joao");
        assert_eq!(normalize_text("A\u{301}gata"), "agata");
    }

    #[test]
    fn collapse_whitespace_joins_runs() {
        assert_eq!(collapse_whitespace("  Oi,\n\n  tudo\tbem? "), "Oi, tudo bem?");
        assert_eq!(collapse_whitespace(""), "");
    }

    #[test]
    fn truncate_chars_counts_characters() {
        assert_eq!(truncate_chars("ação", 2), "aç");
        assert_eq!(truncate_chars("oi", 10), "oi");
    }

    #[test]
    fn percent_decode_handles_utf8_and_keeps_plus() {
        assert_eq!(percent_decode("Ol%C3%A1%20mundo"), "Olá mundo");
        assert_eq!(percent_decode("a+b"), "a+b");
        assert_eq!(percent_decode("linha%0Aoutra"), "linha\noutra");
    }

    #[test]
    fn percent_decode_leaves_broken_escapes() {
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(percent_decode("%4"), "%4");
    }
}
