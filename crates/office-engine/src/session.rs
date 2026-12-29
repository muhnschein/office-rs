// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::columns;
use crate::note::{self, Note};
use crate::opendocument;
use crate::sheet::BookView;
use crate::slides::SlidesView;
use crate::text::TextView;
use crate::view::{Content, View};
use office_core::kind::is_not_yet_readable;
use office_core::{DocumentKind, Format, Limits};
use serde_json::json;
use std::fmt::Display;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Unknown,
    NotYet,
    Unreadable,
    Empty,
    TooLarge,
    Locked,
    TooOld,
    Damaged,
    Refused,
}

impl Failure {
    pub fn name(self) -> &'static str {
        match self {
            Failure::Unknown => "unknown",
            Failure::NotYet => "not-yet",
            Failure::Unreadable => "unreadable",
            Failure::Empty => "empty",
            Failure::TooLarge => "too-large",
            Failure::Locked => "locked",
            Failure::TooOld => "too-old",
            Failure::Damaged => "damaged",
            Failure::Refused => "refused",
        }
    }

    fn of_name(name: &str) -> Failure {
        if is_not_yet_readable(name) {
            Failure::NotYet
        } else {
            Failure::Unknown
        }
    }

    fn from_engine(message: &str) -> Failure {
        let says = |words: &[&str]| words.iter().any(|word| message.contains(word));
        if says(&["password", "encrypted"]) {
            Failure::Locked
        } else if says(&["BIFF5", "6.0/95"]) {
            Failure::TooOld
        } else if says(&["too large"]) {
            Failure::TooLarge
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub original: Arc<[u8]>,
    pub written: Vec<u8>,
    pub format: Format,
}

enum Open {
    Text(Box<wordcraft_engine::Session>),
    Book(Box<gridcraft_engine::Session>),
    Slides(Box<deckcraft_engine::model::Presentation>),
}

impl Open {
    fn from_bytes(format: Format, bytes: &[u8]) -> Result<(Open, Option<Note>), Failure> {
        if bytes.is_empty() {
            return Err(Failure::Empty);
        }
        let name = format!("document.{}", format.extension());
        let failed = |error: &dyn Display| Failure::from_engine(&error.to_string());
        Ok(match format.kind() {
            DocumentKind::Text => {
                let document = wordcraft_engine::io::open_bytes(&name, bytes).map_err(|e| failed(&e))?;
                let note = note::on_text(&document);
                let mut session = wordcraft_engine::Session::new(document);
                session.view.proofing = false;
                session.view.mode = wordcraft_layout::ViewMode::Web;
                (Open::Text(Box::new(session)), note)
            }
            DocumentKind::Sheet => {
                let mut session = gridcraft_engine::Session::new();
                let base64 = gridcraft_engine::io::base64_encode(bytes);
                let file = json!({"name": name, "base64": base64, "readOnly": true});
                let told = session.execute("file.open", file).map_err(|e| failed(&e))?;
                if matches!(format, Format::Ods | Format::Csv) {
                    columns::widen_to_fit(&mut session).map_err(|e| failed(&e))?;
                }
                (Open::Book(Box::new(session)), note::on_sheet(format, &told))
            }
            DocumentKind::Slides => {
                let (slides, damage) =
                    deckcraft_engine::cmd::file::open_checked(&name, bytes).map_err(|e| failed(&e))?;
                let note = (!damage.is_empty()).then_some(Note::PartsMissing);
                (Open::Slides(Box::new(slides)), note)
            }
        })
    }

    fn to_bytes(&self, saved_as: Format, original: &[u8]) -> Result<Vec<u8>, Failure> {
        match self {
            Open::Text(session) if saved_as == Format::Odt => opendocument::save(&session.doc, original),
            Open::Text(session) => wordcraft_engine::io::save_bytes("document.docx", &session.doc).ok(),
            Open::Book(session) => session
                .doc()
                .ok()
                .and_then(|document| gridcraft_engine::io::save_bytes(&document.wb, "document.xlsx").ok()),
            Open::Slides(slides) => deckcraft_engine::cmd::file::save_bytes(slides, "pptx").ok(),
        }
        .ok_or(Failure::Refused)
    }
}

fn format_of(name: &str) -> Result<Format, Failure> {
    Format::of_file_name(name).ok_or_else(|| Failure::of_name(name))
}

pub fn resave(name: &str, bytes: &[u8]) -> Result<Vec<u8>, Failure> {
    let format = format_of(name)?;
    let (open, _) = Open::from_bytes(format, bytes)?;
    open.to_bytes(format.saved_as().ok_or(Failure::Refused)?, bytes)
}

pub fn view_of(name: &str, bytes: &[u8], limits: Limits) -> Result<View, Failure> {
    Session::from_bytes(name, bytes.to_vec(), limits)?.view()
}

pub(crate) struct Session {
    open: Open,
    format: Format,
    note: Option<Note>,
    original: Arc<[u8]>,
    limits: Limits,
    revision: u64,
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
        format_of(&name)?;
        Session::from_bytes(&name, read(path, limits.file_bytes)?, limits)
    }

    pub fn from_bytes(name: &str, bytes: Vec<u8>, limits: Limits) -> Result<Session, Failure> {
        let format = format_of(name)?;
        let (open, note) = Open::from_bytes(format, &bytes)?;
        Ok(Session {
            open,
            format,
            note,
            original: bytes.into(),
            limits,
            revision: 0,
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
        self.revision += 1;
        let content = match &mut self.open {
            Open::Text(session) => {
                let layout = session.layout();
                Content::Text(Box::new(TextView::new(session.doc.clone(), layout)))
            }
            Open::Book(session) => {
                let book = Arc::clone(&session.doc().map_err(|_| Failure::Damaged)?.wb);
                Content::Book(BookView::new(book, self.limits.cell_characters))
            }
            Open::Slides(slides) => Content::Slides(Box::new(SlidesView::new(slides.as_ref().clone()))),
        };
        Ok(View::new(self.revision, self.note, content))
    }

    pub fn change(&mut self, change: &Change) -> Result<(), Failure> {
        let Change::Cell { page, cell, input } = change;
        if self.format.saved_as().is_none() {
            return Err(Failure::Refused);
        }
        let Open::Book(session) = &mut self.open else {
            return Err(Failure::Refused);
        };
        let book = Arc::clone(&session.doc().map_err(|_| Failure::Refused)?.wb);
        let sheet = BookView::new(book, 0)
            .sheet_index(*page)
            .ok_or(Failure::Refused)?;
        let input = json!({"sheet": sheet, "cell": cell, "input": input});
        session
            .execute("cell.set", input)
            .map(drop)
            .map_err(|_| Failure::Refused)
    }

    pub fn save(&self) -> Result<Saved, Failure> {
        let format = self.format.saved_as().ok_or(Failure::Refused)?;
        Ok(Saved {
            original: Arc::clone(&self.original),
            written: self.open.to_bytes(format, &self.original)?,
            format,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_read_up_to_the_limit() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("five");
        std::fs::write(&path, b"12345").unwrap();
        assert_eq!(read(&path, 5).as_deref(), Ok(&b"12345"[..]));
        assert_eq!(read(&path, 4), Err(Failure::TooLarge));
    }

    #[test]
    fn a_file_longer_than_it_says_is_refused_too() {
        let path = Path::new("/proc/self/status");
        assert_eq!(std::fs::metadata(path).unwrap().len(), 0);
        assert_eq!(read(path, 10), Err(Failure::TooLarge));
        assert!(read(path, 1 << 20).unwrap().len() > 10);
    }

    #[test]
    fn every_failure_has_the_name_the_page_asks_for() {
        let page = include_str!("../../../qml/pages/DocumentPage.qml");
        for failure in [
            Failure::Unknown,
            Failure::NotYet,
            Failure::Unreadable,
            Failure::Empty,
            Failure::TooLarge,
            Failure::Locked,
            Failure::TooOld,
        ] {
            let case = format!("case \"{}\":", failure.name());
            assert_eq!(page.matches(&case).count(), 2, "text and hint for {failure:?}");
        }
        assert_eq!(
            (Failure::Damaged.name(), Failure::Refused.name()),
            ("damaged", "refused")
        );
    }
}
