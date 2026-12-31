// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::HashMap;

const MOST_LETTERS: usize = 3;
const MOST_DIGITS: usize = 7;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub start: usize,
    pub end: usize,
    pub sheet: Option<String>,
    pub name: String,
    pub number: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pointed {
    pub text: String,
    pub start: usize,
    pub caret: usize,
}

#[must_use]
pub fn is_formula(text: &str) -> bool {
    text.starts_with('=')
}

#[must_use]
pub fn references(text: &str) -> Vec<Reference> {
    let mut found: Vec<Reference> = Vec::new();
    if !is_formula(text) {
        return found;
    }
    let mut at = 1;
    let mut sheet = None;
    let mut numbers = HashMap::new();
    let (mut counted, mut place) = (0, 0);
    while at < text.len() {
        let (end, token) = token(text, at);
        let named = match token {
            Token::Sheet(name) => {
                sheet = Some(name);
                at = end;
                continue;
            }
            Token::Lines(name) => Some(name),
            Token::Other => None,
        };
        let on = sheet.take();
        if let Some(name) = named {
            let next = numbers.len();
            let number = *numbers.entry((on.clone(), name.clone())).or_insert(next);
            let start = place + units(&text[counted..at]);
            place = start + units(&text[at..end]);
            counted = end;
            found.push(Reference {
                start,
                end: place,
                sheet: on,
                name,
                number,
            });
        }
        at = end;
    }
    found
}

#[must_use]
pub fn point(text: &str, caret: usize, last: Option<usize>, name: &str) -> Option<Pointed> {
    if !is_formula(text) {
        return None;
    }
    let inside = references(text)
        .into_iter()
        .find(|part| part.sheet.is_none() && part.start < caret && caret < part.end)
        .map(|part| (byte(text, part.start), byte(text, part.end)));
    let caret = byte(text, caret);
    let end = caret + length_of(&text[caret..], |c| is_word(c) || c == ':');
    let again = last
        .map(|last| byte(text, last))
        .filter(|start| *start < caret && is_area(&text[*start..end]));
    let (start, end) = match (inside, again) {
        (Some(whole), _) => whole,
        (None, Some(start)) => (start, end),
        (None, None) => (caret, free_until(text, caret)?),
    };
    let start_units = units(&text[..start]);
    Some(Pointed {
        text: format!("{}{name}{}", &text[..start], &text[end..]),
        start: start_units,
        caret: start_units + units(name),
    })
}

fn free_until(text: &str, caret: usize) -> Option<usize> {
    let before = text[..caret].trim_end();
    let expects = before.ends_with(['=', '(', '+', '-', '*', '/', '^', '&', '<', '>', ',', ';', ':']);
    let quoted = before.matches('"').count() % 2 == 1;
    let word = length_of(&text[caret..], is_word);
    let replaceable = word == 0 || is_area(&text[caret..caret + word]);
    (expects && !quoted && replaceable).then_some(caret + word)
}

enum Token {
    Sheet(String),
    Lines(String),
    Other,
}

fn token(text: &str, at: usize) -> (usize, Token) {
    let rest = &text[at..];
    let first = rest.chars().next().unwrap_or(' ');
    match first {
        '"' => (at + quoted(rest, '"'), Token::Other),
        '[' => (
            at + rest.split_inclusive(']').next().map_or(rest.len(), str::len),
            Token::Other,
        ),
        '\'' => {
            let length = quoted(rest, '\'');
            if rest[length..].starts_with('!') {
                let name = rest[1..length - 1].replace("''", "'");
                (at + length + 1, Token::Sheet(name))
            } else {
                (at + length, Token::Other)
            }
        }
        first if is_word(first) => word(text, at),
        first => (at + first.len_utf8(), Token::Other),
    }
}

fn word(text: &str, at: usize) -> (usize, Token) {
    let length = length_of(&text[at..], is_word);
    let end = at + length;
    let rest = &text[end..];
    if rest.starts_with('!') {
        return (end + 1, Token::Sheet(text[at..end].to_owned()));
    }
    let second = rest.strip_prefix(':').map_or(0, |rest| length_of(rest, is_word));
    let far = end + 1 + second;
    if second > 0 && is_area(&text[at..far]) && !text[far..].starts_with('(') {
        return (far, Token::Lines(plain(&text[at..far])));
    }
    if is_cell(&text[at..end]) && !rest.starts_with('(') {
        return (end, Token::Lines(plain(&text[at..end])));
    }
    (end, Token::Other)
}

fn quoted(text: &str, mark: char) -> usize {
    let mut from = 1;
    while let Some(next) = text[from..].find(mark) {
        from += next + 1;
        if !text[from..].starts_with(mark) {
            return from;
        }
        from += 1;
    }
    text.len()
}

fn plain(name: &str) -> String {
    name.replace('$', "").to_ascii_uppercase()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | '$' | '\\')
}

fn split(name: &str) -> Option<(usize, usize)> {
    let name = name.strip_prefix('$').unwrap_or(name);
    let letters = length_of(name, |c| c.is_ascii_alphabetic());
    let rest = &name[letters..];
    let digits = match rest.strip_prefix('$') {
        Some(digits) if letters > 0 && !digits.is_empty() => digits,
        _ => rest,
    };
    let sound = digits.bytes().all(|b| b.is_ascii_digit())
        && !digits.starts_with('0')
        && letters <= MOST_LETTERS
        && digits.len() <= MOST_DIGITS;
    sound.then_some((letters, digits.len()))
}

fn is_cell(name: &str) -> bool {
    split(name).is_some_and(|(letters, digits)| letters > 0 && digits > 0)
}

fn is_area(name: &str) -> bool {
    let Some((first, second)) = name.split_once(':') else {
        return is_cell(name);
    };
    let shape = |name: &str| split(name).map(|(letters, digits)| (letters > 0, digits > 0));
    let shape_of_first = shape(first);
    shape_of_first.is_some_and(|shape| shape != (false, false)) && shape_of_first == shape(second)
}

fn length_of(text: &str, wanted: impl Fn(char) -> bool) -> usize {
    text.find(|c: char| !wanted(c)).unwrap_or(text.len())
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

fn byte(text: &str, units: usize) -> usize {
    let mut passed = 0;
    for (at, c) in text.char_indices() {
        if passed >= units {
            return at;
        }
        passed += c.len_utf16();
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(String, usize)> {
        let name = |r: Reference| match r.sheet {
            Some(sheet) => (format!("{sheet}|{}", r.name), r.number),
            None => (r.name, r.number),
        };
        references(text).into_iter().map(name).collect()
    }

    fn names(text: &str) -> Vec<String> {
        found(text).into_iter().map(|(name, _)| name).collect()
    }

    fn pointed(text: &str, last: Option<usize>, name: &str) -> Option<String> {
        let caret = text.find('|').unwrap();
        let clean = text.replace('|', "");
        point(&clean, units(&text[..caret]), last, name).map(|p| {
            let at = byte(&p.text, p.caret);
            format!("{}|{}", &p.text[..at], &p.text[at..])
        })
    }

    #[test]
    fn cells_and_areas_are_found_with_their_place() {
        let text = "=ö+$b$5*SUM(C1:C9)";
        let all = references(text);
        assert_eq!(names(text), ["B5", "C1:C9"]);
        assert_eq!((all[0].start, all[0].end), (3, 7));
        assert_eq!((all[1].start, all[1].end), (12, 17));
        assert_eq!(names("=A:C+$2:$14+A1:B$2"), ["A:C", "2:14", "A1:B2"]);
        assert_eq!(names("=XFD1048576"), ["XFD1048576"]);
    }

    #[test]
    fn a_stray_dollar_makes_no_reference() {
        for text in ["=$$5:$$6", "=A$:B$", "=A1$"] {
            assert_eq!(names(text), [""; 0], "{text}");
        }
    }

    #[test]
    fn the_same_cell_keeps_its_number() {
        assert_eq!(
            found("=B5*C5+b5+D1"),
            [("B5", 0), ("C5", 1), ("B5", 0), ("D1", 2)].map(|(name, n)| (name.to_owned(), n))
        );
        assert_eq!(
            found("=B5+Two!B5+B5").iter().map(|f| f.1).collect::<Vec<_>>(),
            [0, 1, 0]
        );
    }

    #[test]
    fn sheet_names_go_with_the_next_cell_only() {
        assert_eq!(
            names("=Costs!B5+C5+'It''s \"2\"'!$D$1:D2"),
            ["Costs|B5", "C5", "It's \"2\"|D1:D2"]
        );
        assert_eq!(names("=Costs!x+B5"), ["B5"]);
        assert_eq!(names("='B5'+C1"), ["C1"]);
    }

    #[test]
    fn words_that_only_look_like_cells_are_left_alone() {
        for text in [
            "B5",
            "5+B5",
            "=\"B5\"",
            "=\"a\"\"B5\"",
            "=\"B5",
            "=LOG10(1)",
            "=ABCD1",
            "=A0",
            "=A12345678",
            "=B5x",
            "=Table[B5]",
            "=Table[B5",
            "=B",
            "=5",
            "=$",
            "=B$",
            "=x.B5",
            "=5:B5",
            "='B5",
            "=A1:LOG10(2)",
        ] {
            let expected: &[&str] = match text {
                "=5:B5" => &["B5"],
                "=A1:LOG10(2)" => &["A1"],
                _ => &[],
            };
            assert_eq!(names(text), expected, "{text}");
        }
        assert_eq!(names("=\"a\"&B5&\"b\""), ["B5"]);
        assert_eq!(names("=Table[x]+B5"), ["B5"]);
    }

    #[test]
    fn a_tapped_cell_goes_where_the_formula_expects_one() {
        for (before, after) in [
            ("=|", "=B5|"),
            ("=2*|", "=2*B5|"),
            ("=SUM(|)", "=SUM(B5|)"),
            ("=SUM(A1; |)", "=SUM(A1; B5|)"),
            ("=A1:|", "=A1:B5|"),
            ("=\"é😀\"&|+1", "=\"é😀\"&B5|+1"),
            ("=|$C$7+1", "=B5|+1"),
        ] {
            assert_eq!(pointed(before, None, "B5").as_deref(), Some(after), "{before}");
        }
        for sign in "=(+-*/^&<>,;:".chars() {
            let (before, after) = (format!("=2{sign}|"), format!("=2{sign}B5|"));
            assert_eq!(pointed(&before, None, "B5"), Some(after), "{before}");
        }
        for text in [
            "12|", "1+|", "|=", "=A1|", "=(1)|", "=\"a+|\"", "=|SUM(1)", "=1|+2", "=(1)|A1",
        ] {
            assert_eq!(pointed(text, None, "B5"), None, "{text}");
        }
    }

    #[test]
    fn a_tapped_cell_replaces_the_whole_one_around_the_caret() {
        for (before, after) in [
            ("=1+$A|$12*2", "=1+B5|*2"),
            ("=SUM(B2:B|4)", "=SUM(B5|)"),
            ("=SUM(B|2:B4)+1", "=SUM(B5|)+1"),
            ("=\"é😀\"&a|1", "=\"é😀\"&B5|"),
        ] {
            assert_eq!(pointed(before, None, "B5").as_deref(), Some(after), "{before}");
            assert_eq!(pointed(before, Some(1), "B5").as_deref(), Some(after), "{before}");
        }
        assert_eq!(
            pointed("=SUM(B2:B|4)", Some(8), "B5").as_deref(),
            Some("=SUM(B5|)")
        );
        for text in ["=\"A|1\"", "=Two!A|1", "=LOG|10(1)", "A|1"] {
            assert_eq!(pointed(text, None, "B5"), None, "{text}");
        }
    }

    #[test]
    fn the_next_tap_replaces_the_cell_tapped_before() {
        let first = point("=1+", 3, None, "B5").unwrap();
        assert_eq!((first.text.as_str(), first.start, first.caret), ("=1+B5", 3, 5));
        let second = point(&first.text, first.caret, Some(first.start), "C10").unwrap();
        assert_eq!(
            (second.text.as_str(), second.start, second.caret),
            ("=1+C10", 3, 6)
        );
        assert_eq!(
            pointed("=SUM(B2:B4|)", Some(5), "B2:B9").as_deref(),
            Some("=SUM(B2:B9|)")
        );
        assert_eq!(
            pointed("=SUM(B2:B4|)", Some(8), "B7").as_deref(),
            Some("=SUM(B2:B7|)")
        );
        assert_eq!(pointed("=1+$B|$5*2", Some(3), "C1").as_deref(), Some("=1+C1|*2"));
        assert_eq!(pointed("=1+B5+|", Some(3), "C1").as_deref(), Some("=1+B5+C1|"));
        assert_eq!(pointed("=1+B5*2|", Some(3), "C1"), None);
        assert_eq!(pointed("=1+|B5", Some(3), "C1").as_deref(), Some("=1+C1|"));
        assert_eq!(pointed("=1|+B5", Some(3), "C1"), None);
        assert_eq!(pointed("=(1)|B5", Some(4), "C1"), None);
        assert_eq!(pointed("=Two!B|2:B4", Some(5), "C1").as_deref(), Some("=Two!C1|"));
    }

    #[test]
    fn the_next_tap_finds_the_cell_after_letters_of_any_size() {
        let first = point("=\"é😀\"&", 7, None, "B5").unwrap();
        assert_eq!(
            (first.text.as_str(), first.start, first.caret),
            ("=\"é😀\"&B5", 7, 9)
        );
        let second = point(&first.text, first.caret, Some(first.start), "C10").unwrap();
        assert_eq!(
            (second.text.as_str(), second.start, second.caret),
            ("=\"é😀\"&C10", 7, 10)
        );
    }
}
