// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit;
use super::BookView;
use crate::session::Change;
use gridcraft_engine::core::{region, CellRef};
use gridcraft_engine::model::{CalcMode, Workbook};
use gridcraft_engine::{display, DocState, Session, Trust};
use serde_json::json;
use std::sync::Arc;

pub(crate) struct Scratch {
    session: Session,
}

impl Scratch {
    pub fn new() -> Scratch {
        let mut session = Session::new();
        let empty = DocState::from_saved(Workbook::new(), None, String::new(), Trust::FromFile);
        session.add_document(empty);
        Scratch { session }
    }

    pub fn load(&mut self, book: &Workbook) {
        let mut copy = book.clone();
        copy.calc.mode = CalcMode::Manual;
        self.put(Arc::new(copy));
        self.session.clipboard = None;
    }

    pub fn book(&self) -> Option<&Arc<Workbook>> {
        edit::book(&self.session).ok()
    }

    pub fn edit(&mut self, change: impl FnOnce(&mut Session) -> Result<(), String>) -> bool {
        let before = self.book().cloned();
        change(&mut self.session).unwrap_or_default();
        if let Ok(doc) = self.session.doc_mut() {
            doc.undo.clear();
        }
        let both = before.zip(self.book().cloned());
        both.is_some_and(|(before, after)| !Arc::ptr_eq(&before, &after))
    }

    pub fn result(&mut self, page: usize, cell: &str, input: &str) -> Option<String> {
        let before = Arc::clone(self.book()?);
        let sheet = edit::sheet_index(&before, page)?;
        let at = CellRef::parse(cell)?;
        let tried = edit::set_cell(&mut self.session, page, cell, input);
        let after = Arc::clone(self.book()?);
        self.put(before);
        tried.ok()?;
        Some(display::cell_text(&after, after.sheet(sheet)?, at))
    }

    pub fn copied(&mut self, page: usize, area: &str) -> Option<String> {
        let copied = edit::on_area(&mut self.session, page, area, "edit.copy", json!({}));
        self.session.clipboard = None;
        copied.ok()?["text"].as_str().map(str::to_owned)
    }

    fn put(&mut self, book: Arc<Workbook>) {
        if let Ok(doc) = self.session.doc_mut() {
            doc.wb = book;
            doc.undo.clear();
            doc.redo.clear();
        }
    }
}

pub(crate) struct Sketch {
    scratch: Scratch,
    characters: usize,
    waiting: Vec<(u64, Change)>,
    lost: bool,
}

pub(crate) struct Drawn {
    pub last: u64,
    pub book: BookView,
}

pub(crate) fn set_region(session: &mut Session, locale: &str) {
    if let Some(region) = region::find(locale) {
        session.set_system_region(region);
    }
}

impl Sketch {
    pub fn new(characters: usize) -> Sketch {
        Sketch {
            scratch: Scratch::new(),
            characters,
            waiting: Vec::new(),
            lost: true,
        }
    }

    pub fn step(&mut self, number: u64, change: Change) -> Option<Drawn> {
        let changed = self.apply(&change);
        self.waiting.push((number, change));
        changed.then(|| self.drawn(number)).flatten()
    }

    pub fn settle(&mut self, last: u64, book: &Workbook) -> Option<Drawn> {
        self.waiting.retain(|(number, _)| *number > last);
        self.scratch.load(book);
        self.lost = false;
        let waiting = std::mem::take(&mut self.waiting);
        let mut newest = None;
        for (number, change) in &waiting {
            if self.apply(change) {
                newest = Some(*number);
            }
        }
        self.waiting = waiting;
        self.drawn(newest?)
    }

    pub fn scratch(&mut self) -> &mut Scratch {
        &mut self.scratch
    }

    fn apply(&mut self, change: &Change) -> bool {
        if self.lost {
            return false;
        }
        match change {
            Change::Cell { page, cell, input } => self
                .scratch
                .edit(|session| edit::set_cell(session, *page, cell, input)),
            Change::Area {
                page,
                area,
                tool,
                value,
            } if edit::keeps_places(tool) => self
                .scratch
                .edit(|session| edit::use_tool(session, *page, area, tool, value)),
            _ => {
                self.lost = true;
                false
            }
        }
    }

    fn drawn(&self, last: u64) -> Option<Drawn> {
        let book = Arc::clone(self.scratch.book()?);
        Some(Drawn {
            last,
            book: BookView::new(book, self.characters),
        })
    }
}
