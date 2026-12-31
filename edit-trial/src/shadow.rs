#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Replace {
        back: usize,
        fwd: usize,
        text: String,
        preedit: usize,
    },
    Backspace,
    Enter,
    Place(usize),
}

#[derive(Debug, PartialEq)]
pub enum Adopted {
    Quietly,
    Interrupting,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Para {
    pub text: String,
    pub caret: usize,
    pub anchor: usize,
}

#[derive(Default)]
pub struct Shadow {
    text: Vec<char>,
    caret: usize,
    anchor: usize,
    preedit: usize,
}

pub struct ImeEvent<'a> {
    pub preedit: &'a str,
    pub commit: &'a str,
    pub from: i32,
    pub len: i32,
    pub place: i32,
}

fn units(text: &[char]) -> i32 {
    text.iter().map(|c| c.len_utf16() as i32).sum()
}

fn at_units(text: &[char], units: i32) -> usize {
    let mut left = units;
    for (i, c) in text.iter().enumerate() {
        if left <= 0 {
            return i;
        }
        left -= c.len_utf16() as i32;
    }
    text.len()
}

impl Shadow {
    pub fn surrounding(&self) -> String {
        let (a, b) = (self.caret - self.preedit, self.caret);
        self.text[..a].iter().chain(&self.text[b..]).collect()
    }

    pub fn cursor(&self) -> i32 {
        units(&self.text[..self.caret - self.preedit])
    }

    pub fn anchor(&self) -> i32 {
        if self.preedit > 0 {
            self.cursor()
        } else {
            units(&self.text[..self.anchor])
        }
    }

    pub fn composing(&self) -> bool {
        self.preedit > 0
    }

    pub fn ime(&mut self, e: &ImeEvent) -> Vec<Edit> {
        let had_selection = self.anchor != self.caret;
        let mut new: Vec<char> = self.surrounding().chars().collect();
        let mut at = self.caret - self.preedit;
        let changes = !e.commit.is_empty() || !e.preedit.is_empty() || e.len > 0;
        if had_selection && changes {
            let (a, b) = (self.anchor.min(self.caret), self.anchor.max(self.caret));
            new.drain(a..b);
            at = a;
        }
        let base = units(&new[..at]);
        let start = at_units(&new, base + e.from);
        let end = at_units(&new, base + e.from + e.len.max(0)).max(start);
        new.splice(start..end, e.commit.chars());
        if changes {
            at = start + e.commit.chars().count();
        }
        if e.place >= 0 {
            at = at_units(&new, e.place);
        }
        let preedit: Vec<char> = e.preedit.chars().collect();
        let composed = preedit.len();
        new.splice(at..at, preedit);
        at += composed;
        let edits = if had_selection && changes {
            let from = self.anchor.min(self.caret);
            let text: String = new.get(from..at).unwrap_or_default().iter().collect();
            vec![Edit::Replace {
                back: 0,
                fwd: 0,
                text,
                preedit: composed,
            }]
        } else {
            self.difference(&new, at, composed)
        };
        (self.text, self.caret, self.anchor, self.preedit) = (new, at, at, composed);
        edits
    }

    fn difference(&self, new: &[char], at: usize, preedit: usize) -> Vec<Edit> {
        let old = &self.text;
        let same = |a: &[char], b: &[char]| a.iter().zip(b).take_while(|(x, y)| x == y).count();
        let head = same(&old[..self.caret], new);
        let (old_rest, new_rest) = (&old[self.caret..], &new[head.max(at.min(new.len()))..]);
        let tail = old_rest
            .iter()
            .rev()
            .zip(new_rest.iter().rev())
            .take_while(|(x, y)| x == y)
            .count();
        let text: String = new[head..new.len() - tail].iter().collect();
        let (back, fwd) = (self.caret - head, old.len() - tail - self.caret);
        let mut out = Vec::new();
        if back > 0 || fwd > 0 || !text.is_empty() || preedit != self.preedit {
            out.push(Edit::Replace {
                back,
                fwd,
                text,
                preedit,
            });
        }
        if new.len() - tail != at {
            out.push(Edit::Place(at));
        }
        out
    }

    pub fn replaces(&self, e: &ImeEvent) -> String {
        let text: Vec<char> = self.surrounding().chars().collect();
        let base = self.cursor() + e.from;
        let start = at_units(&text, base);
        let end = at_units(&text, base + e.len.max(0)).max(start);
        text[start..end].iter().collect()
    }

    pub fn finish(&mut self) {
        self.preedit = 0;
    }

    pub fn backspace(&mut self) -> Edit {
        self.preedit = 0;
        let edit = if self.anchor != self.caret {
            let (a, b) = (self.anchor.min(self.caret), self.anchor.max(self.caret));
            self.text.drain(a..b);
            self.caret = a;
            Edit::Backspace
        } else if self.caret > 0 {
            self.caret -= 1;
            self.text.remove(self.caret);
            Edit::Replace {
                back: 1,
                fwd: 0,
                text: String::new(),
                preedit: 0,
            }
        } else {
            Edit::Backspace
        };
        self.anchor = self.caret;
        edit
    }

    pub fn enter(&mut self) -> Edit {
        self.text.drain(..self.anchor.max(self.caret));
        (self.caret, self.anchor, self.preedit) = (0, 0, 0);
        Edit::Enter
    }

    #[cfg(test)]
    pub fn para(&self) -> Para {
        Para {
            text: self.text.iter().collect(),
            caret: self.caret,
            anchor: self.anchor,
        }
    }

    pub fn adopt(&mut self, para: &Para) -> Adopted {
        let text: Vec<char> = para.text.chars().collect();
        let caret = para.caret.min(text.len());
        let anchor = para.anchor.min(text.len());
        let composed = &self.text[self.caret - self.preedit..self.caret];
        let kept = anchor == caret && text[..caret].ends_with(composed);
        let had = self.preedit;
        if !kept {
            self.preedit = 0;
        }
        (self.text, self.caret, self.anchor) = (text, caret, anchor);
        if had > 0 && !kept {
            Adopted::Interrupting
        } else {
            Adopted::Quietly
        }
    }
}
