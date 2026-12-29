// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::engine::{News, Question};
use crate::session::Change;
use crate::sheet::sketch::{Drawn, Sketch};
use crate::view::{Content, View};
use office_core::Limits;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

pub(crate) enum Hint {
    Step(u64, Change),
    Ask(u64, Question),
    News(News),
}

struct Desk<'a, T> {
    sketch: Sketch,
    limits: Limits,
    heap_used: fn() -> u64,
    shown: Option<Arc<Content>>,
    revision: u64,
    tell: &'a T,
}

pub(crate) fn draw(limits: Limits, heap_used: fn() -> u64, heard: &Receiver<Hint>, tell: &impl Fn(News)) {
    let mut desk = Desk {
        sketch: Sketch::new(limits.cell_characters),
        limits,
        heap_used,
        shown: None,
        revision: 0,
        tell,
    };
    while let Ok(hint) = heard.recv() {
        let hints = newest_result_only(std::iter::once(hint).chain(heard.try_iter()).collect());
        for hint in hints {
            desk.take(hint);
        }
    }
}

fn newest_result_only(mut hints: Vec<Hint>) -> Vec<Hint> {
    let asks_result = |hint: &Hint| matches!(hint, Hint::Ask(_, Question::Result { .. }));
    let newest = hints.iter().rposition(asks_result);
    let mut at = 0;
    hints.retain(|hint| {
        let keep = !asks_result(hint) || Some(at) == newest;
        at += 1;
        keep
    });
    hints
}

impl<T: Fn(News)> Desk<'_, T> {
    fn take(&mut self, hint: Hint) {
        match hint {
            Hint::Step(number, change) => {
                if let Some(drawn) = self.guarded(|sketch| sketch.step(number, change)) {
                    self.show_drawn(drawn);
                }
            }
            Hint::Ask(number, question) => {
                let answer = self.guarded(|sketch| match question {
                    Question::Result { page, cell, input } => sketch.scratch().result(page, &cell, &input),
                    Question::Copied { page, area } => sketch.scratch().copied(page, &area),
                });
                (self.tell)(News::Told(number, answer));
            }
            Hint::News(News::Shown(view)) => {
                let book = view.book();
                match self.guarded(|sketch| sketch.settle(view.last_step, book?)) {
                    Some(drawn) => self.show_drawn(drawn),
                    None => self.show(&view),
                }
            }
            Hint::News(news) => (self.tell)(news),
        }
    }

    fn guarded<A>(&mut self, work: impl FnOnce(&mut Sketch) -> Option<A>) -> Option<A> {
        let has_room = (self.heap_used)() < self.limits.heap_bytes / 2;
        let done = has_room.then(|| catch_unwind(AssertUnwindSafe(|| work(&mut self.sketch))).ok());
        done.flatten().unwrap_or_else(|| {
            self.sketch = Sketch::new(self.limits.cell_characters);
            None
        })
    }

    fn show_drawn(&mut self, drawn: Drawn) {
        self.show(&View {
            revision: 0,
            last_step: drawn.last,
            can_undo: true,
            can_redo: false,
            unsaved: true,
            passage: None,
            content: Arc::new(Content::Book(Box::new(drawn.book))),
        });
    }

    fn show(&mut self, view: &View) {
        let content = Arc::clone(&view.content);
        if !self
            .shown
            .as_ref()
            .is_some_and(|shown| Arc::ptr_eq(shown, &content))
        {
            self.revision += 1;
        }
        self.shown = Some(Arc::clone(&content));
        (self.tell)(News::Shown(Arc::new(View {
            revision: self.revision,
            last_step: view.last_step,
            can_undo: view.can_undo,
            can_redo: view.can_redo,
            unsaved: view.unsaved,
            passage: None,
            content,
        })));
    }
}

#[cfg(test)]
mod tests;
