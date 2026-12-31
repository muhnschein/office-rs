use crate::shadow::{Adopted, ImeEvent, Shadow};
use crate::word::{Op, Touch, View};
use serde_json::Value;
use std::collections::VecDeque;

#[derive(Clone)]
pub enum Input {
    Ime {
        preedit: String,
        commit: String,
        from: i32,
        len: i32,
        place: i32,
    },
    Typed(String),
    Backspace,
    Enter,
    Touch(Touch),
    Run(String, Value),
    Save(String),
}

#[derive(Default)]
pub struct Desk {
    pub shadow: Shadow,
    pub sent: u64,
    pub reset: bool,
    moved: bool,
    waiting: VecDeque<Input>,
}

impl Desk {
    pub fn give(&mut self, input: Input, send: &mut dyn FnMut(Op)) {
        let key = !matches!(input, Input::Touch(_) | Input::Run(..) | Input::Save(_));
        if (key && self.moved) || !self.waiting.is_empty() {
            self.waiting.push_back(stale(input, &mut self.reset));
            return;
        }
        self.pass(input, send);
    }

    fn pass(&mut self, input: Input, send: &mut dyn FnMut(Op)) {
        let mut out = Vec::new();
        match input {
            Input::Ime {
                preedit,
                commit,
                from,
                len,
                place,
            } => {
                let mut e = ImeEvent {
                    preedit: &preedit,
                    commit: &commit,
                    from,
                    len,
                    place,
                };
                if len > 0 && !preedit.is_empty() && self.shadow.replaces(&e) != preedit {
                    self.reset = true;
                    (e.preedit, e.from, e.len) = ("", 0, 0);
                }
                out.extend(self.shadow.ime(&e).into_iter().map(Op::Edit));
            }
            Input::Typed(text) => {
                self.shadow.finish();
                let e = ImeEvent {
                    preedit: "",
                    commit: &text,
                    from: 0,
                    len: 0,
                    place: -1,
                };
                out.extend(self.shadow.ime(&e).into_iter().map(Op::Edit));
            }
            Input::Backspace => out.push(Op::Edit(self.shadow.backspace())),
            Input::Enter => out.push(Op::Edit(self.shadow.enter())),
            Input::Touch(t) => out.push(Op::Touch(t)),
            Input::Run(id, v) => out.push(Op::Run(id, v)),
            Input::Save(path) => out.push(Op::Save(path)),
        }
        for op in out {
            if !matches!(op, Op::Edit(_)) {
                self.shadow.finish();
                self.moved = true;
            }
            self.sent += 1;
            send(op);
        }
    }

    pub fn adopt(&mut self, v: &View, send: &mut dyn FnMut(Op)) {
        if v.seq != self.sent {
            return;
        }
        self.moved = false;
        self.reset |= self.shadow.adopt(&v.para) == Adopted::Interrupting;
        while !self.moved
            && let Some(input) = self.waiting.pop_front()
        {
            self.pass(input, send);
        }
    }
}

fn stale(input: Input, reset: &mut bool) -> Input {
    match input {
        Input::Ime {
            preedit, commit, len, ..
        } if len > 0 => {
            *reset |= !preedit.is_empty();
            Input::Ime {
                preedit: String::new(),
                commit,
                from: 0,
                len: 0,
                place: -1,
            }
        }
        other => other,
    }
}
