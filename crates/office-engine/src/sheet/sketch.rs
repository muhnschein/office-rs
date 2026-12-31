// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit;
use super::{BookView, Decoded};
use crate::session::Change;
use gridcraft_engine::core::CellRef;
use gridcraft_engine::model::{CalcMode, Workbook};
use gridcraft_engine::{display, DocState, Session, Trust};
use std::sync::Arc;

pub(crate) struct Scratch {
    session: Session,
    lost: bool,
}

impl Scratch {
    pub fn new() -> Scratch {
        let mut session = Session::new();
        let empty = DocState::from_saved(Workbook::new(), None, String::new(), Trust::FromFile);
        session.add_document(empty);
        Scratch { session, lost: true }
    }

    pub fn load(&mut self, book: &Workbook) {
        let mut copy = book.clone();
        copy.calc.mode = CalcMode::Manual;
        self.put(Arc::new(copy));
        self.session.clipboard = None;
        self.lost = false;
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
        if self.lost {
            return None;
        }
        let before = Arc::clone(self.book()?);
        let sheet = edit::sheet_index(&before, page)?;
        let at = CellRef::parse(cell)?;
        let tried = edit::set_cell(&mut self.session, page, cell, input);
        let after = Arc::clone(self.book()?);
        self.put(before);
        tried.ok()?;
        Some(display::cell_text(&after, after.sheet(sheet)?, at))
    }

    fn apply(&mut self, change: &Change) -> bool {
        if self.lost {
            return false;
        }
        match change {
            Change::Cell { page, cell, input } | Change::Lend { page, cell, input } => {
                self.edit(|session| edit::set_cell(session, *page, cell, input))
            }
            Change::Area {
                page,
                area,
                tool,
                value,
            } if edit::keeps_places(tool) => {
                self.edit(|session| edit::use_tool(session, *page, area, tool, value))
            }
            _ => {
                self.lost = true;
                false
            }
        }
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
    pictures: Decoded,
    waiting: Vec<(u64, Change)>,
}

pub(crate) struct Drawn {
    pub last: u64,
    pub book: BookView,
}

impl Sketch {
    pub fn new(characters: usize) -> Sketch {
        Sketch {
            scratch: Scratch::new(),
            characters,
            pictures: Decoded::default(),
            waiting: Vec::new(),
        }
    }

    pub fn step(&mut self, number: u64, change: Change) -> Option<Drawn> {
        self.waiting.push((number, change));
        let (_, change) = self.waiting.last()?;
        let changed = self.scratch.apply(change);
        changed.then(|| self.drawn(number)).flatten()
    }

    pub fn reset(&mut self) {
        self.scratch = Scratch::new();
        self.pictures = Decoded::default();
    }

    pub fn settle(&mut self, last: u64, shown: Option<&BookView>) -> Option<Drawn> {
        self.waiting.retain(|(number, _)| *number > last);
        let shown = shown?;
        self.pictures = shown.decoded();
        self.scratch.load(shown.workbook());
        let mut newest = None;
        for (number, change) in &self.waiting {
            if self.scratch.apply(change) {
                newest = Some(*number);
            }
        }
        self.drawn(newest?)
    }

    pub fn scratch(&mut self) -> &mut Scratch {
        &mut self.scratch
    }

    fn drawn(&self, last: u64) -> Option<Drawn> {
        let book = Arc::clone(self.scratch.book()?);
        Some(Drawn {
            last,
            book: BookView::with_pictures(book, self.characters, Arc::clone(&self.pictures)),
        })
    }
}
