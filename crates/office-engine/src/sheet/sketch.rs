// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit::{self, Scratch};
use super::BookView;
use crate::session::Change;
use gridcraft_engine::model::Workbook;
use std::sync::Arc;

pub struct Sketch {
    scratch: Scratch,
    characters: usize,
    waiting: Vec<(u64, Change)>,
    lost: bool,
}

pub struct Drawn {
    pub last: u64,
    pub book: BookView,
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
        let drawn = self.draw(number, &change);
        self.waiting.push((number, change));
        drawn
    }

    pub fn settle(&mut self, last: u64, book: &Workbook) -> Option<Drawn> {
        self.waiting.retain(|(number, _)| *number > last);
        self.scratch.load(book);
        self.lost = false;
        let waiting = std::mem::take(&mut self.waiting);
        let mut newest = None;
        for (number, change) in &waiting {
            newest = self.draw(*number, change).or(newest);
        }
        self.waiting = waiting;
        newest
    }

    pub fn scratch(&mut self) -> &mut Scratch {
        &mut self.scratch
    }

    fn draw(&mut self, number: u64, change: &Change) -> Option<Drawn> {
        if self.lost {
            return None;
        }
        let before = Arc::clone(self.scratch.book()?);
        let session = self.scratch.session();
        let done = match change {
            Change::Cell { page, cell, input } => edit::set_cell(session, *page, cell, input),
            Change::Area {
                page,
                area,
                tool,
                value,
            } if edit::keeps_places(tool) => edit::use_tool(session, *page, area, tool, value),
            _ => {
                self.lost = true;
                return None;
            }
        };
        done.ok()?;
        let book = self.scratch.book()?;
        (!Arc::ptr_eq(book, &before)).then(|| Drawn {
            last: number,
            book: BookView::new(Arc::clone(book), self.characters),
        })
    }
}
