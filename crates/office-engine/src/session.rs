// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::sheet::BookView;
use crate::slides::SlidesView;
use crate::text::{Passage, TextStep, TextView, Writer};
use crate::view::{Content, View};
use office_core::{DocumentKind, Limits};
use serde_json::json;
use std::fmt::Display;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Unknown,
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
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refusal(pub String);

impl Refusal {
    pub(crate) fn from_engine(error: impl Display) -> Refusal {
        Refusal(error.to_string())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub original: Arc<[u8]>,
    pub written: Vec<u8>,
}

enum Open {
    Text(Box<wordcraft_engine::Session>),
    Book(Box<gridcraft_engine::Session>),
    Slides(Box<deckcraft_engine::model::Presentation>),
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
                session.view.mode = wordcraft_layout::ViewMode::Web;
                Open::Text(Box::new(session))
            }
            DocumentKind::Sheet => {
                let mut session = gridcraft_engine::Session::new();
                let base64 = gridcraft_engine::io::base64_encode(bytes);
                let file = json!({"name": name, "base64": base64, "readOnly": true});
                session.execute("file.open", file).map_err(|e| failed(&e))?;
                Open::Book(Box::new(session))
            }
            DocumentKind::Slides => {
                let (slides, _) =
                    deckcraft_engine::cmd::file::open_checked(name, bytes).map_err(|e| failed(&e))?;
                Open::Slides(Box::new(slides))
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
            Open::Slides(slides) => deckcraft_engine::cmd::file::save_bytes(slides, "pptx").ok(),
        }
        .ok_or(Failure::Refused)
    }

    fn mark(&self) -> Result<Mark, Failure> {
        Ok(match self {
            Open::Text(session) => Mark::Text {
                edits: session.rev(),
                width: session.view.web_width,
            },
            Open::Book(session) => Mark::Book(workbook(session)?),
            Open::Slides(_) => Mark::Slides,
        })
    }

    fn content(&mut self, limits: Limits) -> Result<Content, Failure> {
        Ok(match self {
            Open::Text(session) => {
                let layout = session.layout();
                Content::Text(Box::new(TextView::new(session.doc.clone(), layout)))
            }
            Open::Book(session) => Content::Book(BookView::new(workbook(session)?, limits.cell_characters)),
            Open::Slides(slides) => Content::Slides(Box::new(SlidesView::new(slides.as_ref().clone()))),
        })
    }

    fn history(&self) -> (bool, bool) {
        match self {
            Open::Text(session) => (session.can_undo(), session.can_redo()),
            Open::Book(session) => session.doc().map_or((false, false), |document| {
                (!document.undo.is_empty(), !document.redo.is_empty())
            }),
            Open::Slides(_) => (false, false),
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
            Open::Slides(_) => return Err(Refusal::default()),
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

fn workbook(session: &gridcraft_engine::Session) -> Result<Arc<gridcraft_engine::model::Workbook>, Failure> {
    let document = session.doc().map_err(|_| Failure::Damaged)?;
    Ok(Arc::clone(&document.wb))
}

pub fn resave(name: &str, bytes: &[u8]) -> Result<Vec<u8>, Failure> {
    Open::from_bytes(name, bytes)?.to_bytes()
}

pub fn view_of(name: &str, bytes: &[u8], limits: Limits) -> Result<View, Failure> {
    Session::from_bytes(name, bytes.to_vec(), limits)?.view()
}

pub(crate) struct Session {
    open: Open,
    writer: Writer,
    original: Arc<[u8]>,
    limits: Limits,
    shown: Option<(Mark, Arc<Content>)>,
    revision: u64,
    last_step: u64,
}

enum Mark {
    Text { edits: u64, width: f32 },
    Book(Arc<gridcraft_engine::model::Workbook>),
    Slides,
}

impl Mark {
    fn same(&self, other: &Mark) -> bool {
        match (self, other) {
            (Mark::Text { edits, width }, Mark::Text { edits: e, width: w }) => edits == e && width == w,
            (Mark::Book(book), Mark::Book(other)) => Arc::ptr_eq(book, other),
            _ => matches!((self, other), (Mark::Slides, Mark::Slides)),
        }
    }
}

pub(crate) fn read(path: &Path, most: u64) -> Result<Vec<u8>, Failure> {
    let about = std::fs::metadata(path).map_err(|_| Failure::Unreadable)?;
    if !about.is_file() {
        return Err(Failure::Unreadable);
    }
    if about.len() > most {
        return Err(Failure::TooLarge);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(about.len()).unwrap_or(0));
    let file = File::open(path).map_err(|_| Failure::Unreadable)?;
    file.take(most + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Failure::Unreadable)?;
    if bytes.len() as u64 > most {
        return Err(Failure::TooLarge);
    }
    Ok(bytes)
}

impl Session {
    pub fn open(path: &Path, limits: Limits) -> Result<Session, Failure> {
        let name = path
            .file_name()
            .map(std::ffi::OsStr::to_string_lossy)
            .unwrap_or_default();
        DocumentKind::of_file_name(&name).ok_or(Failure::Unknown)?;
        Session::from_bytes(&name, read(path, limits.file_bytes)?, limits)
    }

    fn from_bytes(name: &str, bytes: Vec<u8>, limits: Limits) -> Result<Session, Failure> {
        Ok(Session {
            open: Open::from_bytes(name, &bytes)?,
            writer: Writer::default(),
            original: bytes.into(),
            limits,
            shown: None,
            revision: 0,
            last_step: 0,
        })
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
        let known = self.shown.take().filter(|(shown, _)| shown.same(&mark));
        let content = match known {
            Some((_, content)) => content,
            None => {
                self.revision += 1;
                Arc::new(self.open.content(self.limits)?)
            }
        };
        self.shown = Some((mark, Arc::clone(&content)));
        let (can_undo, can_redo) = self.open.history();
        let passage = match (&self.open, content.as_ref()) {
            (Open::Text(session), Content::Text(text)) => {
                Some(Passage::new(session, text, self.writer.composed()))
            }
            _ => None,
        };
        Ok(View {
            revision: self.revision,
            last_step: self.last_step,
            can_undo,
            can_redo,
            content,
            passage,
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
                Open::Book(_) | Open::Slides(_) => Err(Refusal::default()),
            },
        }
    }

    fn run(&mut self, command: &str) -> Result<(), Refusal> {
        self.writer = Writer::default();
        self.open.run(command)
    }

    pub fn save(&self) -> Result<Saved, Failure> {
        Ok(Saved {
            original: Arc::clone(&self.original),
            written: self.open.to_bytes()?,
        })
    }
}
