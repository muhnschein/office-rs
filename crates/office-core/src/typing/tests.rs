// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::arithmetic_side_effects)]
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Go {
    To(usize),
    Select(usize, usize),
}

#[derive(Debug, Default)]
struct Page {
    text: Vec<char>,
    caret: usize,
    anchor: usize,
}

impl Page {
    fn paragraph_start(&self, at: usize) -> usize {
        let before = self.text[..at].iter().rposition(|c| *c == '\n');
        before.map_or(0, |newline| newline + 1)
    }

    fn put(&mut self, start: usize, end: usize, text: &str) {
        self.text.splice(start..end, text.chars());
        self.caret = start + text.chars().count();
        self.anchor = self.caret;
    }

    fn apply(&mut self, step: Step<Go>) {
        let (start, end) = (self.anchor.min(self.caret), self.anchor.max(self.caret));
        match step {
            Step::Command(Go::To(at)) => (self.anchor, self.caret) = (at, at),
            Step::Command(Go::Select(anchor, caret)) => (self.anchor, self.caret) = (anchor, caret),
            Step::Edit(Edit::Replace {
                back, ahead, text, ..
            }) => {
                assert!(
                    start == end || back + ahead == 0,
                    "a replacement next to a selection"
                );
                assert!(!self.text[start - back..start].contains(&'\n'));
                assert!(!self.text[end..end + ahead].contains(&'\n'));
                self.put(start - back, end + ahead, &text);
            }
            Step::Edit(Edit::Backspace) if start == end => self.put(start.saturating_sub(1), end, ""),
            Step::Edit(Edit::Backspace) => self.put(start, end, ""),
            Step::Edit(Edit::Enter) => self.put(start, end, "\n"),
            Step::Edit(Edit::Place(count)) => {
                self.caret = self.paragraph_start(self.caret) + count;
                self.anchor = self.caret;
            }
        }
    }

    fn paragraph(&self) -> Paragraph {
        let (start, end) = (self.anchor.min(self.caret), self.anchor.max(self.caret));
        let from = self.paragraph_start(start);
        if self.paragraph_start(end) == from {
            let length = self.text[from..].iter().take_while(|c| **c != '\n').count();
            return Paragraph {
                text: self.text[from..from + length].iter().collect(),
                caret: self.caret - from,
                anchor: self.anchor - from,
            };
        }
        let count = start - from + 1;
        Paragraph {
            text: self.text[from..start].iter().chain(&['\n']).collect(),
            caret: count,
            anchor: count - 1,
        }
    }
}

#[derive(Default)]
struct Rig {
    page: Page,
    typing: Typing<Go>,
    late: Vec<Step<Go>>,
}

impl Rig {
    fn new(text: &str, caret: usize) -> Self {
        Self::selecting(text, caret, caret)
    }

    fn selecting(text: &str, anchor: usize, caret: usize) -> Self {
        let mut rig = Self {
            page: Page {
                text: text.chars().collect(),
                caret,
                anchor,
            },
            ..Self::default()
        };
        rig.answer();
        rig
    }

    fn answer(&mut self) {
        for step in std::mem::take(&mut self.late) {
            self.page.apply(step);
        }
        let steps = self.typing.adopt(&self.page.paragraph());
        self.late.extend(steps);
    }

    fn settle(&mut self) {
        self.answer();
        while !self.late.is_empty() {
            self.answer();
        }
        self.agree();
    }

    fn agree(&self) {
        let shadow = &self.typing.shadow;
        let known = Paragraph {
            text: shadow.text.iter().collect(),
            caret: shadow.caret,
            anchor: shadow.anchor,
        };
        assert_eq!(known, self.page.paragraph());
    }

    fn give(&mut self, input: Input<Go>) {
        let steps = self.typing.give(input);
        self.late.extend(steps);
    }

    fn write(&mut self, composed: &str, finished: &str, from: i32, length: i32) {
        self.give(Input::Written(Written {
            composed: composed.to_owned(),
            finished: finished.to_owned(),
            from,
            length,
            caret: None,
        }));
    }

    fn compose(&mut self, word: &str) {
        let mut composed = String::new();
        for letter in word.chars() {
            composed.push(letter);
            self.write(&composed, "", 0, 0);
        }
    }

    fn page_text(&mut self) -> String {
        for step in std::mem::take(&mut self.late) {
            self.page.apply(step);
        }
        self.agree();
        self.answer();
        assert!(!self.typing.take_lost_word(), "the keyboard keeps its word");
        self.page.text.iter().collect()
    }
}

#[test]
fn a_composed_word_is_on_the_page_but_not_in_what_the_keyboard_is_told() {
    let mut rig = Rig::new("one two", 4);
    rig.compose("new");
    assert_eq!(rig.page_text(), "one newtwo");
    assert_eq!(rig.typing.text(), "one two");
    assert_eq!((rig.typing.caret(), rig.typing.anchor()), (4, 4));
    rig.write("", "new ", 0, 0);
    assert_eq!(rig.page_text(), "one new two");
    assert_eq!(rig.typing.caret(), 8);
}

#[test]
fn the_composed_length_goes_with_the_edit() {
    let mut rig = Rig::new("", 0);
    rig.write("ab", "x", 0, 0);
    let replace = |text: &str, composed| {
        Step::Edit(Edit::Replace {
            back: 0,
            ahead: 0,
            text: text.to_owned(),
            composed,
        })
    };
    assert_eq!(rig.late, [replace("xab", 2)]);
    rig.write("", "ab", 0, 0);
    assert_eq!(rig.late[1..], [replace("", 0)]);
}

#[test]
fn a_cancelled_word_leaves_the_page() {
    let mut rig = Rig::new("a b", 2);
    rig.compose("new");
    rig.write("", "", 0, 0);
    assert_eq!(rig.page_text(), "a b");
}

#[test]
fn a_suggestion_replaces_the_composed_word() {
    let mut rig = Rig::new("a  b", 2);
    rig.compose("helo");
    rig.write("", "hello ", 0, 0);
    assert_eq!(rig.page_text(), "a hello  b");
}

#[test]
fn punctuation_takes_back_the_space_after_a_suggestion() {
    let mut rig = Rig::new("hello ", 6);
    rig.write("", ", ", -1, 1);
    assert_eq!(rig.page_text(), "hello, ");
}

#[test]
fn text_ahead_of_the_caret_can_be_replaced() {
    let mut rig = Rig::new("say hello now", 6);
    rig.write("", "goodbye", -2, 5);
    assert_eq!(rig.page_text(), "say goodbye now");
    rig.write("", "", 1, 3);
    assert_eq!(rig.page_text(), "say goodbye ");
}

#[test]
fn backspacing_into_a_word_composes_it_again() {
    let mut rig = Rig::new("say hello now", 9);
    rig.give(Input::Backspace);
    assert_eq!(rig.page_text(), "say hell now");
    rig.write("hell", "", -4, 4);
    assert_eq!(rig.page_text(), "say hell now");
    assert_eq!(rig.typing.text(), "say  now");
    rig.write("hel", "", 0, 0);
    rig.write("", "helm ", 0, 0);
    assert_eq!(rig.page_text(), "say helm  now");
}

#[test]
fn a_replacement_that_does_not_fit_the_text_is_refused_and_the_keyboard_told() {
    let mut rig = Rig::new("one two", 7);
    rig.write("hell", "", -4, 4);
    rig.settle();
    assert_eq!(rig.page.text.iter().collect::<String>(), "one two");
    assert!(rig.typing.take_lost_word());
    assert!(!rig.typing.take_lost_word());
}

#[test]
fn typing_replaces_a_selection_made_either_way() {
    for (anchor, caret) in [(4, 7), (7, 4)] {
        let mut rig = Rig::selecting("one two three", anchor, caret);
        assert_eq!(
            [rig.typing.anchor(), rig.typing.caret()].map(usize::try_from),
            [Ok(anchor), Ok(caret)]
        );
        rig.compose("six");
        assert_eq!(rig.page_text(), "one six three");
    }
}

#[test]
fn backspace_takes_a_selection_made_either_way() {
    for (anchor, caret) in [(4, 7), (7, 4)] {
        let mut rig = Rig::selecting("one two three", anchor, caret);
        rig.give(Input::Backspace);
        assert_eq!(rig.page_text(), "one  three");
    }
}

#[test]
fn an_empty_event_leaves_the_selection_alone() {
    let mut rig = Rig::selecting("one two", 0, 3);
    rig.write("", "", 0, 0);
    assert_eq!(rig.late.len(), 0);
    rig.agree();
}

#[test]
fn the_keyboard_can_move_the_caret_and_end_a_selection() {
    for (anchor, caret, place) in [(5, 5, 2), (0, 3, 3), (1, 2, 6)] {
        let mut rig = Rig::selecting("one two", anchor, caret);
        rig.give(Input::Written(Written {
            caret: Some(place),
            ..Written::default()
        }));
        let place = usize::try_from(place).unwrap();
        assert_eq!(rig.late, [Step::Edit(Edit::Place(place))]);
        rig.page_text();
        assert_eq!((rig.page.anchor, rig.page.caret), (place, place));
    }
}

#[test]
fn text_can_be_finished_behind_the_caret_it_asks_for() {
    let mut rig = Rig::new("ab", 1);
    rig.give(Input::Written(Written {
        finished: "()".to_owned(),
        caret: Some(2),
        ..Written::default()
    }));
    assert_eq!(rig.page_text(), "a()b");
    assert_eq!(rig.page.caret, 2);
}

#[test]
fn a_word_typed_over_a_selection_into_the_next_paragraph_goes_on() {
    let mut rig = Rig::selecting("one two\nthree four", 4, 13);
    rig.write("x", "", 0, 0);
    rig.settle();
    rig.write("xy", "", 0, 0);
    assert_eq!(rig.page_text(), "one xy four");
    assert_eq!(rig.typing.text(), "one  four");
}

#[test]
fn enter_and_backspace_split_and_join() {
    let mut rig = Rig::new("onetwo", 3);
    rig.give(Input::Enter);
    assert_eq!(rig.page_text(), "one\ntwo");
    assert_eq!((rig.typing.text().as_str(), rig.typing.caret()), ("two", 0));
    rig.give(Input::Backspace);
    rig.write("x", "", 0, 0);
    rig.settle();
    assert_eq!(rig.page_text(), "onextwo");
}

#[test]
fn enter_replaces_a_selection() {
    let mut rig = Rig::selecting("one two three", 7, 3);
    rig.give(Input::Enter);
    assert_eq!(rig.page_text(), "one\n three");
}

#[test]
fn backspace_and_places_count_what_the_keyboard_counts() {
    let mut rig = Rig::new("a cafe\u{301}", 7);
    rig.give(Input::Backspace);
    assert_eq!(rig.page_text(), "a cafe");
    let mut rig = Rig::new("a👍b👍c", 4);
    assert_eq!(rig.typing.caret(), 6);
    rig.write("", "x", -3, 1);
    assert_eq!(rig.page_text(), "a👍x👍c");
    rig.give(Input::Backspace);
    rig.give(Input::Backspace);
    assert_eq!(rig.page_text(), "a👍c");
}

#[test]
fn a_replacement_outside_the_paragraph_stops_at_its_ends() {
    let mut rig = Rig::new("ab", 1);
    rig.write("", "x", -9, 100);
    assert_eq!(rig.page_text(), "x");
    rig.write("", "y", i32::MAX, i32::MAX);
    assert_eq!(rig.page_text(), "xy");
}

#[test]
fn keys_sent_before_an_answer_arrive_in_order() {
    let mut rig = Rig::default();
    for (composed, finished) in [("h", ""), ("hi", ""), ("", "hi "), ("y", ""), ("", "yo.")] {
        rig.write(composed, finished, 0, 0);
    }
    assert_eq!(rig.typing.text(), "hi yo.");
    assert_eq!(rig.page_text(), "hi yo.");
}

#[test]
fn keys_after_a_command_wait_for_its_answer() {
    let mut rig = Rig::new("hello \nabcdef", 6);
    rig.give(Input::Command(Go::To(13)));
    assert!(rig.typing.is_moving());
    assert!(!rig.typing.is_holding_back());
    rig.write("", ", ", -1, 1);
    assert!(rig.typing.is_holding_back());
    rig.give(Input::Command(Go::To(0)));
    rig.write("x", "", 0, 0);
    assert_eq!(rig.late, [Step::Command(Go::To(13))]);
    rig.answer();
    assert!(rig.typing.is_moving());
    rig.settle();
    assert!(!rig.typing.is_moving());
    assert!(!rig.typing.is_holding_back());
    assert_eq!(rig.page_text(), "xhello \nabcdef, ");
    assert_eq!(rig.typing.text(), "hello ");
}

#[test]
fn commands_after_a_command_go_out_at_once() {
    let mut rig = Rig::new("hello", 0);
    rig.give(Input::Command(Go::To(1)));
    rig.give(Input::Command(Go::To(2)));
    assert_eq!(rig.late.len(), 2);
}

#[test]
fn a_word_taken_back_after_a_tap_does_not_land_in_the_new_place() {
    let mut rig = Rig::new("say hello\none two", 9);
    rig.give(Input::Command(Go::To(17)));
    rig.give(Input::Backspace);
    rig.write("hell", "", -4, 4);
    rig.settle();
    assert_eq!(rig.page.text.iter().collect::<String>(), "say hello\none tw");
    assert!(rig.typing.take_lost_word());
}

#[test]
fn two_words_taken_back_after_a_tap_are_both_lost() {
    let mut rig = Rig::new("say hello\none two", 9);
    rig.give(Input::Command(Go::To(17)));
    rig.write("hell", "", -4, 4);
    rig.write("hel", "", -4, 4);
    rig.settle();
    assert_eq!(rig.page.text.iter().collect::<String>(), "say hello\none two");
    assert!(rig.typing.take_lost_word());
}

#[test]
fn a_command_ends_the_composed_word() {
    let mut rig = Rig::default();
    rig.compose("hel");
    rig.give(Input::Command(Go::To(0)));
    rig.settle();
    assert_eq!(rig.typing.text(), "hel");
    assert_eq!(rig.page_text(), "hel");
}

#[test]
fn a_word_that_no_longer_stands_before_the_caret_is_lost() {
    let mut rig = Rig::new("a ", 2);
    rig.compose("hel");
    rig.page_text();
    rig.page.put(0, 5, "b");
    rig.answer();
    assert!(rig.typing.take_lost_word());
    assert_eq!(rig.typing.text(), "b");
}

#[test]
fn a_key_from_a_real_keyboard_keeps_the_composed_word() {
    let mut rig = Rig::default();
    rig.compose("hel");
    rig.give(Input::Typed("x".to_owned()));
    assert_eq!(rig.page_text(), "helx");
    assert_eq!(rig.typing.text(), "helx");
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % sides
    }

    fn number(&mut self, sides: usize) -> i32 {
        i32::try_from(self.roll(sides)).unwrap()
    }

    fn input(&mut self, length: usize) -> Input<Go> {
        let words = ["", "a", "né", "👍", "ab c"];
        match self.roll(9) {
            0 => Input::Backspace,
            1 => Input::Enter,
            2 => Input::Typed(words[1 + self.roll(4)].to_owned()),
            3 => Input::Command(Go::To(self.roll(length + 1))),
            4 => Input::Command(Go::Select(self.roll(length + 1), self.roll(length + 1))),
            _ => Input::Written(Written {
                composed: words[self.roll(5)].to_owned(),
                finished: words[self.roll(5)].to_owned(),
                from: self.number(5) - 3,
                length: self.number(3),
                caret: (self.roll(6) == 0).then(|| self.number(8)),
            }),
        }
    }
}

#[test]
fn whatever_is_typed_the_kept_paragraph_and_the_page_agree() {
    for seed in 0..400 {
        let mut dice = Dice(seed);
        let mut rig = Rig::new("one two\nthree👍 four\n\nfive", 5);
        for _ in 0..40 {
            let input = dice.input(rig.page.text.len());
            rig.give(input);
            rig.settle();
        }
    }
}
