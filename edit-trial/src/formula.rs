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
    let digits = text.trim_start_matches(|c: char| c.is_ascii_uppercase());
    digits.len() < text.len() && !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

pub fn point(text: &str, caret: usize, last: Option<usize>, name: &str) -> Option<Pointed> {
    if !text.starts_with('=') {
        return None;
    }
    let at = byte(text, caret);
    let before = &text[..at];
    let start = match last {
        Some(start) if start < caret && is_reference(&text[byte(text, start)..at]) => byte(text, start),
        _ => {
            let quotes = before.matches('"').count();
            let open = before
                .trim_end()
                .ends_with(['=', '(', '+', '-', '*', '/', '^', '&', '<', '>', ',', ';', ':']);
            if quotes % 2 == 1 || !open {
                return None;
            }
            at
        }
    };
    let units = |s: &str| s.encode_utf16().count();
    let text = format!("{}{name}{}", &text[..start], &text[at..]);
    Some(Pointed {
        caret: units(&text[..start + name.len()]),
        start: units(&text[..start]),
        text,
    })
}
