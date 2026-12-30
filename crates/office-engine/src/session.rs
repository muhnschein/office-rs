// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::pictures::Pictures;
use crate::sheet::BookView;
use crate::slides::SlidesView;
use crate::text::TextView;
use crate::view::{Content, View};
use office_core::recent::{Presence, Stamp};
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
}

pub fn resave(name: &str, bytes: &[u8]) -> Result<Vec<u8>, Failure> {
    Open::from_bytes(name, bytes)?.to_bytes()
}

pub fn view_of(name: &str, bytes: &[u8], limits: Limits) -> Result<View, Failure> {
    Session::from_bytes(name, bytes.to_vec(), limits)?.view()
}

pub(crate) struct Session {
    open: Open,
    original: Arc<[u8]>,
    limits: Limits,
    pictures: Option<Arc<Pictures>>,
    revision: u64,
    stamp: Option<Stamp>,
}

pub(crate) fn read(path: &Path, most: u64) -> Result<(Vec<u8>, Stamp), Failure> {
    let about = std::fs::metadata(path).map_err(|_| match Presence::of(path) {
        Presence::Here | Presence::Changed => Failure::Unreadable,
        Presence::Gone => Failure::Missing,
        Presence::CardOut => Failure::CardOut,
    })?;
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
    Ok((bytes, Stamp::of(&about)))
}

impl Session {
    pub fn open(path: &Path, limits: Limits) -> Result<Session, Failure> {
        let name = path
            .file_name()
            .map(std::ffi::OsStr::to_string_lossy)
            .unwrap_or_default();
        DocumentKind::of_file_name(&name).ok_or(Failure::Unknown)?;
        let (bytes, stamp) = read(path, limits.file_bytes)?;
        Ok(Session {
            stamp: Some(stamp),
            ..Session::from_bytes(&name, bytes, limits)?
        })
    }

    pub fn from_bytes(name: &str, bytes: Vec<u8>, limits: Limits) -> Result<Session, Failure> {
        let open = Open::from_bytes(name, &bytes)?;
        let pictures = match open {
            Open::Text(_) => Some(Pictures::InText),
            Open::Slides(_) => Some(Pictures::in_slides(&limits)),
            Open::Book(_) => None,
        };
        Ok(Session {
            open,
            original: bytes.into(),
            limits,
            pictures: pictures.map(Arc::new),
            revision: 0,
            stamp: None,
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
                Content::Text(Box::new(TextView::new(
                    session.doc.clone(),
                    layout,
                    self.pictures.clone(),
                )))
            }
            Open::Book(session) => {
                let book = Arc::clone(&session.doc().map_err(|_| Failure::Damaged)?.wb);
                Content::Book(BookView::new(book, self.limits.cell_characters))
            }
            Open::Slides(slides) => {
                let pictures = self.pictures.clone();
                Content::Slides(Box::new(SlidesView::new(slides.as_ref().clone(), pictures)))
            }
        };
        let laid_out_for = match &self.open {
            Open::Text(session) => Some(f64::from(session.view.web_width)),
            Open::Book(_) | Open::Slides(_) => None,
        };
        Ok(View::new(self.revision, self.stamp, laid_out_for, content))
    }

    pub fn change(&mut self, change: &Change) -> Result<(), Failure> {
        let Change::Cell { page, cell, input } = change;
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
        Ok(Saved {
            original: Arc::clone(&self.original),
            written: self.open.to_bytes()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recalculation_can_stop_and_a_cell_nobody_reads_needs_none() {
        let bytes = include_bytes!("../../../tests/documents/budget.xlsx");
        let mut session = Session::from_bytes("budget.xlsx", bytes.to_vec(), Limits::for_memory(0)).unwrap();
        let mut points = |cell: &str| {
            let change = Change::Cell {
                page: 1,
                cell: cell.to_owned(),
                input: "7".to_owned(),
            };
            stop::testing::points(|| session.change(&change).unwrap())
        };
        assert_eq!(points("H40"), 0);
        assert!(points("A2") > 0);
    }

    #[test]
    fn a_file_is_read_up_to_the_limit() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("five");
        std::fs::write(&path, b"12345").unwrap();
        let stamp = Stamp::of(&std::fs::metadata(&path).unwrap());
        assert_eq!(read(&path, 5), Ok((b"12345".to_vec(), stamp)));
        assert_eq!(read(&path, 4), Err(Failure::TooLarge));
    }

    #[test]
    fn a_file_longer_than_it_says_is_refused_too() {
        let path = Path::new("/proc/self/status");
        assert_eq!(std::fs::metadata(path).unwrap().len(), 0);
        assert_eq!(read(path, 10), Err(Failure::TooLarge));
        assert!(read(path, 1 << 20).unwrap().0.len() > 10);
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
