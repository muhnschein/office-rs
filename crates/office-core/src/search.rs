// SPDX-License-Identifier: LGPL-2.1-or-later
use std::ops::Range;

pub const MOST_HITS: usize = 10_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub word: String,
    pub match_case: bool,
    pub whole: bool,
}

impl Query {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.word.trim().is_empty()
    }
}

#[must_use]
pub fn plain(letter: char) -> Option<char> {
    match letter {
        '\u{ad}'
        | '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2069}'
        | '\u{feff}' => None,
        '\u{2018}'..='\u{201b}' | '\u{2032}' => Some('\''),
        '\u{201c}'..='\u{201f}' | '\u{2033}' => Some('"'),
        '\u{2010}' | '\u{2011}' => Some('-'),
        _ if letter.is_whitespace() => Some(' '),
        _ => Some(letter),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Letters {
    text: String,
    origins: Vec<Range<usize>>,
}

impl Letters {
    #[must_use]
    pub fn of(text: &str) -> Self {
        let mut letters = Self::default();
        for (at, letter) in text.chars().enumerate() {
            letters.push(letter, at..at.saturating_add(1));
        }
        letters
    }

    pub fn push(&mut self, letter: char, origin: Range<usize>) {
        if let Some(letter) = plain(letter) {
            self.text.push(letter);
            self.origins.push(origin);
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.origins.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.origins.is_empty()
    }

    #[must_use]
    pub fn origin(&self, found: &Range<usize>) -> Option<Range<usize>> {
        let first = self.origins.get(found.start)?;
        let last = self.origins.get(found.end.checked_sub(1)?)?;
        Some(first.start..last.end)
    }
}

#[must_use]
pub fn beside(at: usize, by: i32, count: usize) -> usize {
    let wrapped = || {
        let at = i64::try_from(at).ok()?.checked_add(i64::from(by))?;
        let at = at.checked_rem_euclid(i64::try_from(count).ok()?)?;
        usize::try_from(at).ok()
    };
    wrapped().unwrap_or(0)
}

#[must_use]
pub fn marked<'a>(text: &'a str, marks: &[(Range<usize>, bool)]) -> Vec<(&'a str, Option<bool>)> {
    let mut parts = Vec::new();
    let mut done = 0;
    let mut place = (0, 0_usize);
    let mut byte = |letter: usize| {
        let (counted, at) = if place.0 <= letter { place } else { (0, 0) };
        let rest = text.get(at..).unwrap_or_default();
        let ahead = rest.char_indices().nth(letter.saturating_sub(counted));
        let ahead = ahead.map_or(rest.len(), |(ahead, _)| ahead);
        place = (letter, at.saturating_add(ahead));
        place.1
    };
    for (range, is_current) in marks {
        let (start, end) = (byte(range.start).max(done), byte(range.end));
        let hit = text.get(start..end).filter(|hit| !hit.is_empty());
        let (Some(before), Some(hit)) = (text.get(done..start), hit) else {
            continue;
        };
        parts.push((before, None));
        parts.push((hit, Some(*is_current)));
        done = end;
    }
    parts.push((text.get(done..).unwrap_or_default(), None));
    parts.retain(|(part, _)| !part.is_empty());
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_letters_stand_for_their_printed_forms() {
        let printed = "it\u{2019}s \u{201c}co\u{ad}op\u{201d}\u{a0}a\u{2011}b\n\u{200f}c\u{202f}d";
        assert_eq!(Letters::of(printed).text(), "it's \"coop\" a-b c d");
        let kept = "\u{2013}\u{2014}éÄß中";
        assert_eq!(Letters::of(kept).text(), kept);
        assert_eq!(plain('\u{2032}'), Some('\''));
        assert_eq!(plain('\u{2033}'), Some('"'));
        assert_eq!(plain('\u{2010}'), Some('-'));
        for unseen in ['\u{feff}', '\u{202a}', '\u{2060}', '\u{2069}'] {
            assert_eq!(plain(unseen), None);
        }
    }

    #[test]
    fn a_hit_knows_where_its_letters_came_from() {
        let mut letters = Letters::default();
        letters.push('a', 0..1);
        letters.push('\u{ad}', 1..3);
        letters.push('1', 3..6);
        letters.push('2', 3..6);
        assert_eq!((letters.len(), letters.is_empty()), (3, false));
        assert_eq!(letters.origin(&(0..2)), Some(0..6));
        assert_eq!(letters.origin(&(2..3)), Some(3..6));
        assert_eq!(letters.origin(&(2..4)), None);
        assert_eq!(letters.origin(&(0..0)), None);
        assert!(Letters::default().is_empty());
        assert_eq!(Letters::of("co\u{ad}op").origin(&(1..3)), Some(1..4));
    }

    #[test]
    fn stepping_goes_round() {
        assert_eq!([0, 1, 2].map(|at| beside(at, 1, 3)), [1, 2, 0]);
        assert_eq!([0, 1, 2].map(|at| beside(at, -1, 3)), [2, 0, 1]);
        assert_eq!(beside(7, 0, 3), 1);
        assert_eq!(beside(0, 1, 0), 0);
    }

    #[test]
    fn marks_cut_a_text_into_parts() {
        let marks = [(1..2, false), (3..5, true)];
        let parts = marked("äbcdöf", &marks);
        assert_eq!(
            parts,
            [
                ("ä", None),
                ("b", Some(false)),
                ("c", None),
                ("dö", Some(true)),
                ("f", None)
            ]
        );
        assert_eq!(marked("ab", &[]), [("ab", None)]);
        assert_eq!(marked("ab", &[(0..9, true)]), [("ab", Some(true))]);
        assert_eq!(
            marked("abc", &[(0..2, true), (1..3, false)]),
            [("ab", Some(true)), ("c", Some(false))]
        );
        assert_eq!(
            marked("abc", &[(0..3, true), (1..2, false)]),
            [("abc", Some(true))]
        );
        assert_eq!(
            marked("abc", &[(2..2, false), (0..1, true)]),
            [("a", Some(true)), ("bc", None)]
        );
        assert_eq!(marked("", &[(0..1, true)]), []);
    }

    #[test]
    fn a_query_of_spaces_asks_for_nothing() {
        let query = |word: &str| Query {
            word: word.to_owned(),
            ..Query::default()
        };
        assert!(query("").is_empty() && query(" \u{a0}").is_empty());
        assert!(!query(" a").is_empty());
    }
}
