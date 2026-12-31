// SPDX-License-Identifier: LGPL-2.1-or-later
use std::ops::Range;
use unicode_bidi::{bidi_class, BidiClass, BidiInfo, Level};
use wordcraft_fonts::is_rtl;

pub fn runs_backwards(text: &str) -> bool {
    let strong = text
        .chars()
        .map(bidi_class)
        .find(|class| matches!(class, BidiClass::L | BidiClass::R | BidiClass::AL));
    matches!(strong, Some(BidiClass::R | BidiClass::AL))
}

pub fn stretches(text: &str, backwards: Option<bool>) -> Vec<(Range<usize>, bool)> {
    if backwards != Some(true) && !text.chars().any(is_rtl) {
        return vec![(0..text.len(), false)];
    }
    let base = backwards.map(|backwards| if backwards { Level::rtl() } else { Level::ltr() });
    let bidi = BidiInfo::new(text, base);
    let mut stretches = Vec::new();
    for paragraph in &bidi.paragraphs {
        let (levels, runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
        stretches.extend(runs.into_iter().map(|run| {
            let turned = levels.get(run.start).is_some_and(Level::is_rtl);
            (run, turned)
        }));
    }
    stretches
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str, backwards: Option<bool>) -> Vec<(&str, bool)> {
        stretches(text, backwards)
            .into_iter()
            .map(|(range, turned)| (text.get(range).unwrap(), turned))
            .collect()
    }

    #[test]
    fn a_line_in_two_directions_is_cut_in_the_order_it_is_shown() {
        assert_eq!(shown("ab cd", None), [("ab cd", false)]);
        assert_eq!(shown("ab שלום", None), [("ab ", false), ("שלום", true)]);
        assert_eq!(shown("שלום ab", None), [("ab", false), ("שלום ", true)]);
        assert_eq!(shown("שלום ab", Some(false)), [("שלום", true), (" ab", false)]);
        assert_eq!(shown("ab!", Some(true)), [("!", true), ("ab", false)]);
    }

    #[test]
    fn the_first_letter_decides_the_direction() {
        assert!(runs_backwards("12 שלום ab"));
        assert!(!runs_backwards("12 ab שלום"));
        assert!(!runs_backwards("12"));
    }
}
