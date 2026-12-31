#[derive(Clone, Debug, PartialEq)]
pub struct Pointed {
    pub text: String,
    pub caret: usize,
    pub start: usize,
}

fn byte(text: &str, units: usize) -> usize {
    let mut n = 0;
    for (i, c) in text.char_indices() {
        if n >= units {
            return i;
        }
        n += c.len_utf16();
    }
    text.len()
}

fn is_reference(text: &str) -> bool {
    let text = text.replace('$', "");
    let digits = text.trim_start_matches(|c: char| c.is_ascii_uppercase());
    digits.len() < text.len() && !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

pub fn point(text: &str, caret: usize, last: Option<usize>, name: &str) -> Option<Pointed> {
    if !text.starts_with('=') {
        return None;
    }
    let at = byte(text, caret);
    let before = &text[..at];
    let rest = text[at..].trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '$');
    let end = text.len() - rest.len();
    let from = before
        .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '$')
        .len();
    let inside = from < at && at < end && is_reference(&text[from..end]) && !rest.starts_with('(');
    let start = match last {
        _ if inside && before.matches('"').count() % 2 == 0 => from,
        Some(start) if start < caret && is_reference(&text[byte(text, start)..end]) => byte(text, start),
        _ => {
            let quotes = before.matches('"').count();
            let open = before
                .trim_end()
                .ends_with(['=', '(', '+', '-', '*', '/', '^', '&', '<', '>', ',', ';', ':']);
            let cut = end > at && !is_reference(&text[at..end]);
            if quotes % 2 == 1 || !open || cut {
                return None;
            }
            at
        }
    };
    let units = |s: &str| s.encode_utf16().count();
    let text = format!("{}{name}{}", &text[..start], &text[end..]);
    Some(Pointed {
        caret: units(&text[..start + name.len()]),
        start: units(&text[..start]),
        text,
    })
}
