// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::SaveProblem;
use crate::pictures::Pictures;
use crate::saving::{quietly, Accepted, Loss, Saver};
use crate::sheet::BookView;
use crate::slides::{Deck, Edited, SlideStep, SlidesView};
use crate::text::{Passage, TextStep, TextView, Writer};
use crate::view::{Content, View, Written};
use deckcraft_engine::model::Presentation;
use office_core::recent::Stamp;
use office_core::{DocumentKind, Limits};
use serde_json::json;
use std::fmt::Display;
use std::sync::Arc;
use wordcraft_engine::doc::{Block, Document};

const BYTES_PER_PARAGRAPH: u64 = 2048;
const BYTES_PER_LETTER: u64 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Unknown,
    Missing,
    CardOut,
    Unreadable,
    TooLarge,
    Locked,
    Damaged,
    Refused,
}

impl Failure {
    pub fn name(self) -> &'static str {
        match self {
            Failure::Unknown => "unknown",
            Failure::Missing => "missing",
            Failure::CardOut => "card-out",
            Failure::Unreadable => "unreadable",
            Failure::TooLarge => "too-large",
            Failure::Locked => "locked",
            Failure::Damaged => "damaged",
            Failure::Refused => "refused",
        }
    }

    fn from_engine(message: &str) -> Failure {
        let message = message.to_ascii_lowercase();
        if message.contains("password") {
            Failure::Locked
        } else {
            Failure::Damaged
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Cell {
        page: usize,
        cell: String,
        input: String,
    },
    Undo,
    Redo,
    Text(TextStep),
    Slide(SlideStep),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refusal(pub String);

impl Refusal {
    pub(crate) fn from_engine(error: impl Display) -> Refusal {
        Refusal(error.to_string())
    }
}

enum Open {
    Text(Box<wordcraft_engine::Session>),
    Book(Box<gridcraft_engine::Session>),
    Slides(Box<Deck>),
}

impl Open {
    fn from_bytes(name: &str, bytes: &[u8]) -> Result<Open, Failure> {
        let kind = DocumentKind::of_file_name(name).ok_or(Failure::Unknown)?;
        let failed = |error: &dyn Display| Failure::from_engine(&error.to_string());
        Ok(match kind {
            DocumentKind::Text => {
                let document = wordcraft_engine::io::open_bytes(name, bytes).map_err(|e| failed(&e))?;
                let mut session = wordcraft_engine::Session::new(document);
                session.view.proofing = false;
                session.prefs.autocorrect.enabled = false;
                session.prefs.paste_adjusts_spacing = false;
                session.clipboard_exports = false;
                session.view.mode = wordcraft_layout::ViewMode::Web;
                Open::Text(Box::new(session))
            }
            DocumentKind::Sheet => {
                let mut session = gridcraft_engine::Session::new();
                let base64 = gridcraft_engine::io::base64_encode(bytes);
                let file = json!({"name": name, "base64": base64, "readOnly": true});
                session.execute("file.open", file).map_err(|e| failed(&e))?;
                session.journal.clear();
                Open::Book(Box::new(session))
            }
            DocumentKind::Slides => {
                let (slides, _) =
                    deckcraft_engine::cmd::file::open_checked(name, bytes).map_err(|e| failed(&e))?;
                Open::Slides(Box::new(Deck::new(slides)))
            }
        })
    }

    fn to_bytes(&self) -> Result<Vec<u8>, Failure> {
        match self {
            Open::Text(session) => wordcraft_engine::io::save_bytes("document.docx", &session.doc).ok(),
            Open::Book(session) => session
                .doc()
                .ok()
                .and_then(|document| gridcraft_engine::io::save_bytes(&document.wb, "document.xlsx").ok()),
            Open::Slides(deck) => deck
                .slides()
                .and_then(|slides| deckcraft_engine::cmd::file::save_bytes(slides, "pptx").ok()),
        }
        .map(|mut bytes| {
            bytes.shrink_to_fit();
            bytes
        })
        .ok_or(Failure::Refused)
    }

    fn laid_out_for(&self) -> Option<f64> {
        match self {
            Open::Text(session) => Some(session.view.web_width.into()),
            Open::Book(_) | Open::Slides(_) => None,
        }
    }

    fn weight(&self) -> u64 {
        match self {
            Open::Text(session) => session.doc.body.iter().map(|block| weight_of(block)).sum(),
            Open::Slides(deck) => deck.weight(),
            Open::Book(_) => 0,
        }
    }

    fn version(&self) -> Result<Version, Failure> {
        Ok(match self {
            Open::Text(session) => Version::Text(session.rev(), Box::new(session.doc.clone())),
            Open::Book(session) => Version::Book(workbook(session)?),
            Open::Slides(deck) => Version::Slides(presentation(deck)?),
        })
    }

    fn mark(&self) -> Result<Mark, Failure> {
        Ok(match self {
            Open::Text(session) => Mark::Text {
                edits: session.rev(),
                width: session.view.web_width,
            },
            Open::Book(session) => Mark::Book(workbook(session)?),
            Open::Slides(deck) => Mark::Slides {
                slides: presentation(deck)?,
                edited: deck.edited(),
            },
        })
    }

    fn content(
        &mut self,
        limits: Limits,
        pictures: Option<Arc<Pictures>>,
        revision: u64,
        before: Option<&Content>,
    ) -> Result<Content, Failure> {
        Ok(match self {
            Open::Text(session) => {
                let layout = session.layout();
                Content::Text(Box::new(TextView::new(session.doc.clone(), layout, pictures)))
            }
            Open::Book(session) => Content::Book(BookView::new(workbook(session)?, limits.cell_characters)),
            Open::Slides(deck) => {
                let before = before.and_then(|content| match content {
                    Content::Slides(before) => Some(before.as_ref()),
                    Content::Text(_) | Content::Book(_) => None,
                });
                let slides = presentation(deck)?;
                let view = SlidesView::new(slides, deck.edited(), revision, before, pictures);
                Content::Slides(Box::new(view))
            }
        })
    }

    fn history(&self) -> (bool, bool) {
        match self {
            Open::Text(session) => (session.can_undo(), session.can_redo()),
            Open::Book(session) => session.doc().map_or((false, false), |document| {
                (!document.undo.is_empty(), !document.redo.is_empty())
            }),
            Open::Slides(deck) => deck.history(),
        }
    }

    fn run(&mut self, command: &str) -> Result<(), Refusal> {
        match self {
            Open::Text(session) => session
                .run_ime(command, &json!({}))
                .map_err(Refusal::from_engine)?,
            Open::Book(session) => session
                .execute(command, json!({}))
                .map_err(Refusal::from_engine)?,
            Open::Slides(deck) => return deck.run(command),
        };
        Ok(())
    }

    fn set_cell(&mut self, page: usize, cell: &str, input: &str) -> Result<(), Refusal> {
        let Open::Book(session) = self else {
            return Err(Refusal::default());
        };
        let book = workbook(session).map_err(|_| Refusal::default())?;
        let sheet = BookView::new(book, 0)
            .sheet_index(page)
            .ok_or_else(Refusal::default)?;
        let input = json!({"sheet": sheet, "cell": cell, "input": input});
        session.execute("cell.set", input).map_err(Refusal::from_engine)?;
        Ok(())
    }
}

fn presentation(deck: &Deck) -> Result<Arc<Presentation>, Failure> {
    deck.slides().cloned().ok_or(Failure::Damaged)
}

fn workbook(session: &gridcraft_engine::Session) -> Result<Arc<gridcraft_engine::model::Workbook>, Failure> {
    let document = session.doc().map_err(|_| Failure::Damaged)?;
    Ok(Arc::clone(&document.wb))
}

fn weight_of(block: &Block) -> u64 {
    match block {
        Block::Para(paragraph) => BYTES_PER_PARAGRAPH + BYTES_PER_LETTER * paragraph.len() as u64,
        Block::Table(table) => {
            let cells = table.rows.iter().flat_map(|row| &row.cells);
            let blocks = cells.flat_map(|cell| cell.blocks.iter());
            blocks.map(|block| weight_of(block)).sum()
        }
    }
}

pub fn resave(name: &str, bytes: &[u8]) -> Result<Vec<u8>, Failure> {
    Open::from_bytes(name, bytes)?.to_bytes()
}

pub fn view_of(name: &str, bytes: &[u8], limits: Limits) -> Result<View, Failure> {
    let usual = keep::transitional(bytes);
    Session::from_bytes(name, usual.as_deref().unwrap_or(bytes), limits)?.view()
}

pub(crate) struct Session {
    open: Open,
    writer: Writer,
    first_weight: u64,
    saved: Version,
    limits: Limits,
    shown: Option<(Mark, Arc<Content>)>,
    pictures: Option<Arc<Pictures>>,
    revision: u64,
    stamp: Option<Stamp>,
    last_step: u64,
}

enum Mark {
    Text {
        edits: u64,
        width: f32,
    },
    Book(Arc<gridcraft_engine::model::Workbook>),
    Slides {
        slides: Arc<Presentation>,
        edited: Option<Edited>,
    },
}

impl Mark {
    fn same(&self, other: &Mark) -> bool {
        match (self, other) {
            (Mark::Text { edits, width }, Mark::Text { edits: e, width: w }) => edits == e && width == w,
            (Mark::Book(book), Mark::Book(other)) => Arc::ptr_eq(book, other),
            (Mark::Slides { slides, edited }, Mark::Slides { slides: s, edited: e }) => {
                Arc::ptr_eq(slides, s) && edited == e
            }
            _ => false,
        }
    }
}

enum Version {
    Text(u64, Box<Document>),
    Book(Arc<gridcraft_engine::model::Workbook>),
    Slides(Arc<Presentation>),
}

impl Version {
    fn is_of(&mut self, open: &Open) -> bool {
        match (self, open) {
            (Version::Text(edits, saved), Open::Text(session)) => {
                let same = *edits == session.rev() || same_document(saved, &session.doc);
                if same {
                    *edits = session.rev();
                }
                same
            }
            (Version::Book(saved), Open::Book(session)) => session
                .doc()
                .is_ok_and(|document| Arc::ptr_eq(saved, &document.wb)),
            (Version::Slides(saved), Open::Slides(deck)) => {
                deck.slides().is_some_and(|slides| Arc::ptr_eq(saved, slides))
            }
            _ => false,
        }
    }
}

fn same_document(one: &Document, other: &Document) -> bool {
    let shared = one.body.iter().zip(&other.body).all(|(a, b)| Arc::ptr_eq(a, b));
    one.body.len() == other.body.len() && shared && one == other
}

impl Session {
    pub fn from_bytes(name: &str, bytes: &[u8], limits: Limits) -> Result<Session, Failure> {
        let mut open = Open::from_bytes(name, bytes)?;
        if let Open::Slides(deck) = &mut open {
            deck.limit_history(&limits);
        }
        let pictures = match open {
            Open::Text(_) => Some(Pictures::InText),
            Open::Slides(_) => Some(Pictures::in_slides(&limits)),
            Open::Book(_) => None,
        };
        Ok(Session {
            first_weight: open.weight(),
            saved: open.version()?,
            open,
            writer: Writer::default(),
            limits,
            shown: None,
            pictures: pictures.map(Arc::new),
            revision: 0,
            last_step: 0,
            stamp: None,
        })
    }

    pub fn with_stamp(self, stamp: Stamp) -> Session {
        Session {
            stamp: Some(stamp),
            ..self
        }
    }

    pub fn set_width(&mut self, points: f64) -> bool {
        let Open::Text(session) = &mut self.open else {
            return false;
        };
        let width = points as f32;
        let new = width.is_finite() && width > 0.0 && session.view.web_width != width;
        if new {
            session.view.web_width = width;
        }
        new
    }

    pub fn view(&mut self) -> Result<View, Failure> {
        let mark = self.open.mark()?;
        let content = match self.shown.take() {
            Some((shown, content)) if shown.same(&mark) => content,
            before => {
                self.revision += 1;
                let before = before.as_ref().map(|(_, content)| content.as_ref());
                let pictures = self.pictures.clone();
                Arc::new(self.open.content(self.limits, pictures, self.revision, before)?)
            }
        };
        self.shown = Some((mark, Arc::clone(&content)));
        let (can_undo, can_redo) = self.open.history();
        let writing = match (&self.open, content.as_ref()) {
            (Open::Text(session), Content::Text(text)) => {
                Written::Text(Box::new(Passage::new(session, text, self.writer.composed())))
            }
            (Open::Slides(deck), Content::Slides(slides)) => deck
                .passage(slides)
                .map_or(Written::Nowhere, |passage| Written::Slide(Box::new(passage))),
            _ => Written::Nowhere,
        };
        Ok(View {
            revision: self.revision,
            last_step: self.last_step,
            can_undo,
            can_redo,
            unsaved: !self.saved.is_of(&self.open),
            stamp: self.stamp,
            laid_out_for: self.open.laid_out_for(),
            content,
            writing,
        })
    }

    pub fn step(&mut self, number: u64, change: &Change) -> Result<(), Refusal> {
        self.last_step = number;
        match change {
            Change::Cell { page, cell, input } => self.open.set_cell(*page, cell, input),
            Change::Undo => self.run("edit.undo"),
            Change::Redo => self.run("edit.redo"),
            Change::Text(step) => match &mut self.open {
                Open::Text(session) => self.writer.step(session, step),
                Open::Slides(deck) => deck.step(step),
                Open::Book(_) => Err(Refusal::default()),
            },
            Change::Slide(step) => match &mut self.open {
                Open::Slides(deck) => deck.change(step),
                Open::Text(_) | Open::Book(_) => Err(Refusal::default()),
            },
        }
    }

    fn run(&mut self, command: &str) -> Result<(), Refusal> {
        self.writer.rest();
        self.open.run(command)
    }

    pub fn save(&mut self, saver: &mut Saver, accepted: Accepted) -> Result<Vec<Loss>, SaveProblem> {
        let grown = self.open.weight().saturating_sub(self.first_weight);
        if !saver.can_write(grown) {
            return Err(SaveProblem::Memory);
        }
        let edited = quietly(|| Some((self.open.to_bytes().ok()?, self.open.version().ok()?)));
        let (edited, version) = edited.flatten().ok_or(SaveProblem::Refused)?;
        let lost = saver.save(edited, grown, accepted)?;
        self.saved = version;
        self.stamp = Some(saver.stamp());
        Ok(lost)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_copy_is_kept_and_without_exports() {
        let bytes = include_bytes!("../../../tests/documents/letter.docx");
        let Ok(Open::Text(mut session)) = Open::from_bytes("letter.docx", bytes) else {
            panic!("a letter opens as text");
        };
        let start = session.sel.focus.clone();
        let mut writer = Writer::default();
        for letters in [2, 1] {
            let mut end = start.clone();
            end.off = letters;
            session.set_selection(wordcraft_engine::Selection {
                anchor: start.clone(),
                focus: end,
            });
            writer.step(&mut session, &TextStep::Copy(String::new())).unwrap();
        }
        assert_eq!(session.clipboard_text, "T");
        assert!(session.clip_history.is_empty());
        assert_eq!(session.clipboard_html.len() + session.clipboard_rtf.len(), 0);
    }

    #[test]
    fn a_recalculation_can_stop_and_a_cell_nobody_reads_needs_none() {
        let bytes = include_bytes!("../../../tests/documents/budget.xlsx");
        let mut session = Session::from_bytes("budget.xlsx", bytes, Limits::for_memory(0)).unwrap();
        let mut points = |cell: &str| {
            let change = Change::Cell {
                page: 1,
                cell: cell.to_owned(),
                input: "7".to_owned(),
            };
            stop::testing::points(|| session.step(1, &change).unwrap())
        };
        assert_eq!(points("H40"), 0);
        assert!(points("A2") > 0);
    }

    #[test]
    fn letters_typed_and_undone_leave_a_letter_as_it_was_saved() {
        let bytes = include_bytes!("../../../tests/documents/letter.docx");
        let mut session = Session::from_bytes("letter.docx", bytes, Limits::for_memory(0)).unwrap();
        assert!(!session.view().unwrap().unsaved);
        let Open::Text(letter) = &mut session.open else {
            panic!("a letter is text");
        };
        letter.run_ime("text.insert", &json!({"text": "x"})).unwrap();
        assert!(session.view().unwrap().unsaved);
        session.step(1, &Change::Undo).unwrap();
        assert!(!session.view().unwrap().unsaved);
        session.step(2, &Change::Redo).unwrap();
        assert!(session.view().unwrap().unsaved);
    }

    #[test]
    fn an_open_sheet_keeps_no_second_copy_of_its_file() {
        let bytes = include_bytes!("../../../tests/documents/budget.xlsx");
        let Open::Book(book) = Open::from_bytes("budget.xlsx", bytes).unwrap() else {
            panic!("a budget is a book");
        };
        assert!(book.journal.is_empty());
    }

    #[test]
    fn every_failure_has_the_name_the_page_asks_for() {
        let page = include_str!("../../../qml/pages/DocumentPage.qml");
        for failure in [
            Failure::Unknown,
            Failure::Missing,
            Failure::CardOut,
            Failure::Unreadable,
            Failure::TooLarge,
            Failure::Locked,
        ] {
            assert!(
                page.contains(&format!("case \"{}\":", failure.name())),
                "{failure:?}"
            );
        }
        assert_eq!(
            (Failure::Damaged.name(), Failure::Refused.name()),
            ("damaged", "refused")
        );
    }
}
