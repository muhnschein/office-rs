// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Replace {
        back: usize,
        ahead: usize,
        text: String,
        composed: usize,
    },
    Backspace,
    Enter,
    Place(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paragraph {
    pub text: String,
    pub caret: usize,
    pub anchor: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub composed: String,
    pub finished: String,
    pub from: i32,
    pub length: i32,
    pub caret: Option<i32>,
}

impl Written {
    fn changes_text(&self) -> bool {
        !self.finished.is_empty() || !self.composed.is_empty() || self.length > 0
    }

    fn without_replacement(self) -> Self {
        Self {
            finished: self.finished,
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input<C> {
    Written(Written),
    Typed(String),
    Backspace,
    Enter,
    Command(C),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step<C> {
    Edit(Edit),
    Command(C),
}

#[derive(Debug, Default)]
struct Shadow {
    text: Vec<char>,
    caret: usize,
    anchor: usize,
    composed: usize,
}

fn units(text: &[char], end: usize) -> i32 {
    let count: usize = text.iter().take(end).map(|c| c.len_utf16()).sum();
    i32::try_from(count).unwrap_or(i32::MAX)
}

fn after_units(text: &[char], units: i32) -> usize {
    let mut passed = 0_i32;
    let reached = |c: &char| {
        let there = passed >= units;
        passed = passed.saturating_add(if c.len_utf16() == 1 { 1 } else { 2 });
        there
    };
    text.iter().position(reached).unwrap_or(text.len())
}

fn shared<'a>(a: impl Iterator<Item = &'a char>, b: impl Iterator<Item = &'a char>) -> usize {
    a.zip(b).take_while(|(x, y)| x == y).count()
}

impl Shadow {
    fn settled(&self) -> Vec<char> {
        let mut text = self.text.clone();
        text.drain(self.settled_caret()..self.caret);
        text
    }

    fn settled_caret(&self) -> usize {
        self.caret.saturating_sub(self.composed)
    }

    fn selection(&self) -> (usize, usize) {
        (self.anchor.min(self.caret), self.anchor.max(self.caret))
    }

    fn is_selecting(&self) -> bool {
        self.anchor != self.caret
    }

    fn replaced(&self, text: &[char], written: &Written) -> (usize, usize) {
        let base = units(text, self.settled_caret()).saturating_add(written.from);
        let start = after_units(text, base);
        let end = after_units(text, base.saturating_add(written.length));
        (start, end.max(start))
    }

    fn fits(&self, written: &Written) -> bool {
        let text = self.settled();
        let (start, end) = self.replaced(&text, written);
        written.length <= 0
            || written.composed.is_empty()
            || text
                .get(start..end)
                .is_some_and(|old| old.iter().copied().eq(written.composed.chars()))
    }

    fn write(&mut self, written: &Written) -> Vec<Edit> {
        if self.composed == 0 && written.caret.is_none() && !written.changes_text() {
            return Vec::new();
        }
        if self.is_selecting() && written.changes_text() {
            return vec![self.write_over_selection(written)];
        }
        let mut new = self.settled();
        let caret = if written.changes_text() {
            let (start, end) = self.replaced(&new, written);
            new.splice(start..end, written.finished.chars());
            start.saturating_add(written.finished.chars().count())
        } else {
            self.settled_caret()
        };
        let caret = written.caret.map_or(caret, |place| after_units(&new, place));
        let composed = written.composed.chars().count();
        new.splice(caret..caret, written.composed.chars());
        let caret = caret.saturating_add(composed);
        let edits = self.difference(&new, caret, composed);
        *self = Self {
            text: new,
            caret,
            anchor: caret,
            composed,
        };
        edits
    }

    fn write_over_selection(&mut self, written: &Written) -> Edit {
        let (start, end) = self.selection();
        let text = format!("{}{}", written.finished, written.composed);
        self.text.splice(start..end, text.chars());
        self.composed = written.composed.chars().count();
        self.caret = start.saturating_add(text.chars().count());
        self.anchor = self.caret;
        Edit::Replace {
            back: 0,
            ahead: 0,
            text,
            composed: self.composed,
        }
    }

    fn difference(&self, new: &[char], caret: usize, composed: usize) -> Vec<Edit> {
        if new == self.text && composed == self.composed {
            return vec![Edit::Place(caret)];
        }
        let after = self.text.iter().skip(self.caret);
        let ahead = after.len();
        let head = shared(self.text.iter().take(self.caret), new.iter());
        let rest = new.iter().skip(head.max(caret));
        let tail = shared(after.rev(), rest.rev());
        let end = new.len().saturating_sub(tail);
        let mut edits = vec![Edit::Replace {
            back: self.caret.saturating_sub(head),
            ahead: ahead.saturating_sub(tail),
            text: new.iter().take(end).skip(head).collect(),
            composed,
        }];
        if end != caret {
            edits.push(Edit::Place(caret));
        }
        edits
    }

    fn backspace(&mut self) -> Edit {
        self.composed = 0;
        let (start, end) = self.selection();
        let edit = if self.is_selecting() || self.caret == 0 {
            self.text.drain(start..end);
            self.caret = start;
            Edit::Backspace
        } else {
            self.caret = self.caret.saturating_sub(1);
            self.text.remove(self.caret);
            Edit::Replace {
                back: 1,
                ahead: 0,
                text: String::new(),
                composed: 0,
            }
        };
        self.anchor = self.caret;
        edit
    }

    fn enter(&mut self) -> Edit {
        let (_, end) = self.selection();
        *self = Self {
            text: self.text.split_off(end),
            ..Self::default()
        };
        Edit::Enter
    }

    fn adopt(&mut self, paragraph: &Paragraph) -> bool {
        let text: Vec<char> = paragraph.text.chars().collect();
        let (caret, anchor) = (paragraph.caret.min(text.len()), paragraph.anchor.min(text.len()));
        let word = self.text.get(self.settled_caret()..self.caret);
        let word = word.unwrap_or_default();
        let before = text.get(..caret).unwrap_or_default();
        let kept = word.is_empty() || caret == anchor && before.ends_with(word);
        *self = Self {
            text,
            caret,
            anchor,
            composed: if kept { self.composed } else { 0 },
        };
        kept
    }
}

#[derive(Debug)]
pub struct Typing<C> {
    shadow: Shadow,
    waiting: VecDeque<Input<C>>,
    moved: bool,
    lost_word: bool,
}

impl<C> Default for Typing<C> {
    fn default() -> Self {
        Self {
            shadow: Shadow::default(),
            waiting: VecDeque::new(),
            moved: false,
            lost_word: false,
        }
    }
}

impl<C> Typing<C> {
    #[must_use]
    pub fn text(&self) -> String {
        self.shadow.settled().iter().collect()
    }

    #[must_use]
    pub fn caret(&self) -> i32 {
        units(&self.shadow.text, self.shadow.settled_caret())
    }

    #[must_use]
    pub fn anchor(&self) -> i32 {
        if self.shadow.composed > 0 {
            self.caret()
        } else {
            units(&self.shadow.text, self.shadow.anchor)
        }
    }

    #[must_use]
    pub fn is_moving(&self) -> bool {
        self.moved
    }

    #[must_use]
    pub fn is_holding_back(&self) -> bool {
        !self.waiting.is_empty()
    }

    pub fn take_lost_word(&mut self) -> bool {
        std::mem::take(&mut self.lost_word)
    }

    pub fn give(&mut self, input: Input<C>) -> Vec<Step<C>> {
        let command = matches!(input, Input::Command(_));
        if self.waiting.is_empty() && (command || !self.moved) {
            return self.pass(input);
        }
        let input = self.for_another_place(input);
        self.waiting.push_back(input);
        Vec::new()
    }

    pub fn adopt(&mut self, paragraph: &Paragraph) -> Vec<Step<C>> {
        self.moved = false;
        if !self.shadow.adopt(paragraph) {
            self.lost_word = true;
        }
        let mut steps = Vec::new();
        while !self.moved {
            let Some(input) = self.waiting.pop_front() else {
                break;
            };
            steps.extend(self.pass(input));
        }
        steps
    }

    fn for_another_place(&mut self, input: Input<C>) -> Input<C> {
        match input {
            Input::Written(written) if written.length > 0 => {
                self.lost_word |= !written.composed.is_empty();
                Input::Written(written.without_replacement())
            }
            other => other,
        }
    }

    fn pass(&mut self, input: Input<C>) -> Vec<Step<C>> {
        let edits = match input {
            Input::Written(written) if self.shadow.fits(&written) => self.shadow.write(&written),
            Input::Written(written) => {
                self.lost_word = true;
                self.shadow.write(&written.without_replacement())
            }
            Input::Typed(finished) => {
                self.shadow.composed = 0;
                self.shadow.write(&Written {
                    finished,
                    ..Written::default()
                })
            }
            Input::Backspace => vec![self.shadow.backspace()],
            Input::Enter => vec![self.shadow.enter()],
            Input::Command(command) => {
                self.shadow.composed = 0;
                self.moved = true;
                return vec![Step::Command(command)];
            }
        };
        edits.into_iter().map(Step::Edit).collect()
    }
}

#[cfg(test)]
mod tests;
