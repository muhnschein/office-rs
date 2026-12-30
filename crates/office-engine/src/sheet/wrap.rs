// SPDX-License-Identifier: LGPL-2.1-or-later
use std::ops::Range;
use unicode_linebreak::{linebreaks, BreakOpportunity};
use unicode_segmentation::UnicodeSegmentation;

const SHORT: usize = 48;

pub fn wrap(text: &str, room: f64, measure: impl Fn(&str) -> f64) -> Vec<String> {
    ranges(text, room, |range| measure(&text[range]))
        .into_iter()
        .map(|range| text[range].to_owned())
        .collect()
}

pub fn ranges(text: &str, room: f64, measure: impl Fn(Range<usize>) -> f64) -> Vec<Range<usize>> {
    let fits = |start: usize, end: usize| measure(trimmed(text, start..end)) <= room;
    let mut lines = Vec::new();
    let (mut start, mut good) = (0, 0);
    for (end, kind) in linebreaks(text) {
        let fitting = good > start && fits(start, end);
        if good > start && !fitting {
            lines.push(trimmed(text, start..good));
            start = good;
        }
        while !fitting && (end - start > SHORT || !fits(start, end)) {
            let cut = longest(text, start..end, |cut| fits(start, cut));
            if cut >= end {
                break;
            }
            lines.push(start..cut);
            start = cut;
        }
        good = end;
        if kind == BreakOpportunity::Mandatory {
            lines.push(trimmed(text, start..end));
            start = end;
        }
    }
    if lines.is_empty() || text.ends_with('\n') {
        lines.push(text.len()..text.len());
    }
    lines
}

fn trimmed(text: &str, line: Range<usize>) -> Range<usize> {
    line.start..line.start + text[line.clone()].trim_end().len()
}

fn longest(text: &str, word: Range<usize>, fits: impl Fn(usize) -> bool) -> usize {
    let after = |at: usize| at + text[at..].graphemes(true).next().map_or(1, str::len);
    let mut good = after(word.start).min(word.end);
    let mut step = 1;
    while good < word.end {
        let mut far = good;
        for _ in 0..step {
            far = if far < word.end { after(far) } else { far };
        }
        match (fits(far), step) {
            (true, _) => (good, step) = (far, step * 2),
            (false, 1) => break,
            (false, _) => step /= 2,
        }
    }
    good
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrapped(text: &str, room: f64) -> Vec<String> {
        wrap(text, room, |text| text.chars().count() as f64)
    }

    #[test]
    fn words_wrap_where_the_room_ends() {
        assert_eq!(wrapped("one two three\nfour", 7.0), ["one two", "three", "four"]);
    }

    #[test]
    fn a_word_wider_than_the_room_is_broken() {
        assert_eq!(
            wrapped("a incomprehensible b", 5.0),
            ["a", "incom", "prehe", "nsibl", "e b"]
        );
        assert_eq!(wrapped("word", 0.0), ["w", "o", "r", "d"]);
    }

    #[test]
    fn a_broken_word_keeps_each_sign_with_its_letter() {
        assert_eq!(wrapped("परियोजना", 7.0), ["परियोज", "ना"]);
        assert_eq!(wrapped("e\u{301}e\u{301}", 1.0), ["e\u{301}", "e\u{301}"]);
    }

    #[test]
    fn empty_lines_stay() {
        assert_eq!(wrapped("a\n\nb\n", 5.0), ["a", "", "b", ""]);
        assert_eq!(wrapped("", 5.0), [""]);
    }

    #[test]
    fn scripts_without_spaces_wrap_between_letters() {
        assert_eq!(wrapped("漢字仮名", 2.0), ["漢字", "仮名"]);
    }

    #[test]
    fn long_words_are_not_measured_whole_for_every_line() {
        for (letters, room) in [(4096, 1.0), (4096, 100.0), (4096, 1e9)] {
            let measured = std::cell::Cell::new(0);
            let lines = wrap(&"a".repeat(letters), room, |text| {
                measured.set(measured.get() + text.len());
                text.len() as f64
            });
            assert_eq!(lines.concat().len(), letters);
            assert!(measured.get() < letters * 20, "{room} {}", measured.get());
        }
    }
}
