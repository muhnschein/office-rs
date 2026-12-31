// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::engine::{News, Question};
use crate::keeping::Keeper;
use crate::note::Note;
use crate::session::Change;
use crate::sheet::sketch::{Drawn, Sketch};
use crate::view::{Content, View, Written};
use office_core::recent::Stamp;
use office_core::Limits;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

pub(crate) enum Hint {
    Step(u64, Change),
    Ask(u64, Question),
    NoteSteps,
    News(News),
}

struct Desk<'a, T> {
    sketch: Sketch,
    limits: Limits,
    heap_used: fn() -> u64,
    keeper: Keeper,
    shown: Option<Arc<Content>>,
    revision: u64,
    stamp: Option<Stamp>,
    note: Option<Note>,
    fixed: bool,
    tell: &'a T,
}

pub(crate) fn draw(
    limits: Limits,
    heap_used: fn() -> u64,
    keeper: Keeper,
    heard: &Receiver<Hint>,
    tell: &impl Fn(News),
) {
    let mut desk = Desk {
        sketch: Sketch::new(limits.cell_characters),
        limits,
        heap_used,
        keeper,
        shown: None,
        revision: 0,
        stamp: None,
        note: None,
        fixed: false,
        tell,
    };
    while let Ok(hint) = heard.recv() {
        let hints = newest_result_only(std::iter::once(hint).chain(heard.try_iter()).collect());
        for hint in hints {
            desk.take(hint);
        }
    }
}

fn newest_result_only(hints: Vec<Hint>) -> Vec<Hint> {
    let asks = |hint: &Hint| matches!(hint, Hint::Ask(..));
    let newest = hints.iter().rposition(asks);
    let hints = hints.into_iter().enumerate();
    hints
        .filter(|(at, hint)| !asks(hint) || Some(*at) == newest)
        .map(|(_, hint)| hint)
        .collect()
}

impl<T: Fn(News)> Desk<'_, T> {
    fn take(&mut self, hint: Hint) {
        match hint {
            Hint::Step(number, change) => {
                self.keeper.hear(number, &change);
                if let Some(drawn) = self.guarded(|sketch| sketch.step(number, change)) {
                    self.show_drawn(drawn);
                }
            }
            Hint::Ask(number, question) => {
                let Question { page, cell, input } = question;
                let answer = self.guarded(|sketch| sketch.scratch().result(page, &cell, &input));
                (self.tell)(News::Told(number, answer));
            }
            Hint::NoteSteps => self.keeper.note_steps(),
            Hint::News(News::Shown(view)) => {
                (self.stamp, self.note, self.fixed) = (view.stamp, view.note, view.fixed);
                let book = view.book().filter(|_| self.has_room());
                match self.guarded(|sketch| sketch.settle(view.last_step, book)) {
                    Some(drawn) => self.show_drawn(drawn),
                    None => self.show(&view),
                }
            }
            Hint::News(news) => (self.tell)(news),
        }
    }

    fn guarded<A>(&mut self, work: impl FnOnce(&mut Sketch) -> Option<A>) -> Option<A> {
        if !self.has_room() {
            self.sketch.reset();
        }
        let done = catch_unwind(AssertUnwindSafe(|| work(&mut self.sketch)));
        done.unwrap_or_else(|_| {
            self.sketch.reset();
            None
        })
    }

    fn has_room(&self) -> bool {
        (self.heap_used)() < self.limits.heap_bytes / 2
    }

    fn show_drawn(&mut self, drawn: Drawn) {
        self.show(&View {
            revision: 0,
            stamp: self.stamp,
            note: self.note,
            fixed: self.fixed,
            last_step: drawn.last,
            can_undo: true,
            can_redo: false,
            unsaved: true,
            counted: false,
            writing: Written::Nowhere,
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
            self.revision = self.revision.saturating_add(1);
        }
        self.shown = Some(Arc::clone(&content));
        (self.tell)(News::Shown(Arc::new(View {
            revision: self.revision,
            last_step: view.last_step,
            can_undo: view.can_undo,
            can_redo: view.can_redo,
            unsaved: view.unsaved,
            counted: view.counted,
            stamp: view.stamp,
            note: view.note,
            fixed: view.fixed,
            writing: Written::Nowhere,
            content,
        })));
    }
}

#[cfg(test)]
mod tests;
