// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::columns;
use crate::note::{self, Note};
use crate::opendocument;
use crate::pictures::Pictures;
use crate::printed::PrintedPages;
use crate::region::{offered, typed_into, Locale};
use crate::sheet::BookView;
use crate::slides::SlidesView;
use crate::text::TextView;
use crate::view::{Content, View};
use gridcraft_engine::core::CellRef;
use office_core::kind::is_not_yet_readable;
use office_core::recent::{Presence, Stamp};
use office_core::{DocumentKind, Format, Limits};
use serde_json::json;
use std::fmt::Display;
use std::fs::File;
use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;

const LOCKED: [&str; 3] = ["password", "encrypted", "encryption"];
const TOO_OLD: [&str; 4] = ["BIFF5", "6.0/95", "PowerPoint 95", "magic 0xA5DB"];
const TOO_LARGE: [&str; 8] = [
    "too large",
    "larger than the size limit",
    "larger than DeckCraft",
    "in the package is larger than",
    "files are larger than",
    "compress to more than",
    "compresses to more than",
    "limit exceeded",
];
const TOO_DEEP: [&str; 1] = ["nested deeper"];
const FIRST_EXCELS: [&[u8]; 3] = [&[0x09, 0x00, 0x04], &[0x09, 0x02, 0x06], &[0x09, 0x04, 0x06]];
const COMPOUND_FILE: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0];
const PACKAGE: &[u8] = b"PK";
const WIDE_TEXT: [&[u8]; 2] = [&[0xFF, 0xFE], &[0xFE, 0xFF]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Unknown,
    NotYet,
    Missing,
    CardOut,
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
            Failure::Missing => "missing",
            Failure::CardOut => "card-out",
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

    fn from_engine(name: &str, message: &str) -> Failure {
        let message = message.replace(name, "");
        let says = |words: &[&str]| words.iter().any(|word| message.contains(word));
        if says(&LOCKED) {
            Failure::Locked
        } else if says(&TOO_OLD) {
            Failure::TooOld
        } else if says(&TOO_LARGE) && !says(&TOO_DEEP) {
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
    pub missing: Option<usize>,
}

enum Open {
    Text(Box<wordcraft_engine::Session>),
    Book(Box<gridcraft_engine::Session>),
    Slides(Box<deckcraft_engine::model::Presentation>),
}

impl Open {
    fn from_bytes(
        name: &str,
        format: Format,
        bytes: &[u8],
        locale: &Locale,
    ) -> Result<(Open, Option<Note>), Failure> {
        look_at(format, bytes)?;
        let failed = |error: &dyn Display| Failure::from_engine(name, &error.to_string());
        Ok(match format.kind() {
            DocumentKind::Text => {
                let document = wordcraft_engine::io::open_bytes(name, bytes).map_err(|e| failed(&e))?;
                let note = note::on_text(&document);
                let mut session = wordcraft_engine::Session::new(document);
                session.view.proofing = false;
                session.view.mode = wordcraft_layout::ViewMode::Web;
                (Open::Text(Box::new(session)), note)
            }
            DocumentKind::Sheet => {
                let mut session = gridcraft_engine::Session::new();
                session.set_system_region(locale.region());
                let base64 = gridcraft_engine::io::base64_encode(bytes);
                let file = json!({"name": name, "base64": base64, "readOnly": true, "csvAsText": true});
                let told = session.execute("file.open", file).map_err(|e| failed(&e))?;
                let note = note::on_sheet(&told);
                if format == Format::Csv || note == Some(Note::ValuesOnly) {
                    let document = session.doc_mut().map_err(|e| failed(&e))?;
                    columns::widen_to_fit(&mut document.wb);
                    document.saved = Arc::clone(&document.wb);
                }
                (Open::Book(Box::new(session)), note)
            }
            DocumentKind::Slides => {
                let (slides, damage) =
                    deckcraft_engine::cmd::file::open_checked(name, bytes).map_err(|e| failed(&e))?;
                let note = (!damage.is_empty()).then_some(Note::PartsMissing);
                (Open::Slides(Box::new(slides)), note)
            }
        })
    }

    fn to_bytes(&self, saved_as: Format, original: &[u8]) -> Result<(Vec<u8>, Option<usize>), Failure> {
        let bytes = match self {
            Open::Text(session) if saved_as == Format::Odt => {
                let written = opendocument::save(&session.doc, original).ok_or(Failure::Refused)?;
                return Ok((written.bytes, Some(written.missing)));
            }
            Open::Text(session) => wordcraft_engine::io::save_bytes("document.docx", &session.doc).ok(),
            Open::Book(session) => session
                .doc()
                .ok()
                .and_then(|document| gridcraft_engine::io::save_bytes(&document.wb, "document.xlsx").ok()),
            Open::Slides(slides) => deckcraft_engine::cmd::file::save_bytes(slides, "pptx").ok(),
        };
        Ok((bytes.ok_or(Failure::Refused)?, None))
    }
}

fn format_of(name: &str) -> Result<Format, Failure> {
    Format::of_file_name(name).ok_or_else(|| Failure::of_name(name))
}

fn look_at(format: Format, bytes: &[u8]) -> Result<(), Failure> {
    let starts = |marks: &[&[u8]]| marks.iter().any(|mark| bytes.starts_with(mark));
    if bytes.is_empty() {
        Err(Failure::Empty)
    } else if format != Format::Xls || starts(&[COMPOUND_FILE, PACKAGE]) || starts(&WIDE_TEXT) {
        Ok(())
    } else if starts(&FIRST_EXCELS) {
        Err(Failure::TooOld)
    } else if bytes.contains(&0) {
        Err(Failure::Damaged)
    } else {
        Ok(())
    }
}

pub fn resave(name: &str, bytes: &[u8]) -> Result<Vec<u8>, Failure> {
    let session = Session::from_bytes(name, bytes.to_vec(), Limits::for_memory(0), &Locale::default())?;
    Ok(session.save()?.written)
}

pub fn view_of(name: &str, bytes: &[u8], limits: Limits) -> Result<View, Failure> {
    Session::from_bytes(name, bytes.to_vec(), limits, &Locale::default())?.view()
}

pub(crate) struct Session {
    open: Open,
    format: Format,
    note: Option<Note>,
    original: Arc<[u8]>,
    limits: Limits,
    pictures: Option<Arc<Pictures>>,
    revision: u64,
    stamp: Option<Stamp>,
    printed: Option<Arc<PrintedPages>>,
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
    pub fn open(path: &Path, limits: Limits, locale: &Locale) -> Result<Session, Failure> {
        let name = path
            .file_name()
            .map(std::ffi::OsStr::to_string_lossy)
            .unwrap_or_default();
        format_of(&name)?;
        let (bytes, stamp) = read(path, limits.file_bytes)?;
        Ok(Session {
            stamp: Some(stamp),
            ..Session::from_bytes(&name, bytes, limits, locale)?
        })
    }

    pub fn from_bytes(
        name: &str,
        bytes: Vec<u8>,
        limits: Limits,
        locale: &Locale,
    ) -> Result<Session, Failure> {
        let format = format_of(name)?;
        let (open, note) = Open::from_bytes(name, format, &bytes, locale)?;
        let pictures = match open {
            Open::Text(_) => Some(Pictures::InText),
            Open::Slides(_) | Open::Book(_) => Some(Pictures::in_slides(&limits)),
        };
        Ok(Session {
            open,
            format,
            note,
            original: bytes.into(),
            limits,
            pictures: pictures.map(Arc::new),
            revision: 0,
            stamp: None,
            printed: None,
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
                Content::Book(Box::new(BookView::new(book, self.limits.cell_characters)))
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
        Ok(View::new(
            self.revision,
            self.stamp,
            self.note,
            laid_out_for,
            content,
        ))
    }

    pub fn printed_pages(&mut self) -> Option<Arc<PrintedPages>> {
        let Open::Text(session) = &self.open else {
            return None;
        };
        if self.printed.is_none() {
            let pages = catch_unwind(AssertUnwindSafe(|| PrintedPages::of(&session.doc)));
            self.printed = Some(Arc::new(pages.unwrap_or_default()));
        }
        self.printed.clone()
    }

    pub fn change(&mut self, change: &Change) -> Result<(), Failure> {
        let Change::Cell { page, cell, input } = change;
        self.saved_as()?;
        let Open::Book(session) = &mut self.open else {
            return Err(Failure::Refused);
        };
        let book = Arc::clone(&session.doc().map_err(|_| Failure::Refused)?.wb);
        let sheet = BookView::new(Arc::clone(&book), 0)
            .sheet_index(*page)
            .ok_or(Failure::Refused)?;
        let at = CellRef::parse(cell);
        let unchanged = at.zip(book.sheet(sheet)).is_some_and(|(at, sheet)| {
            let formula = sheet.cell(at).and_then(|cell| cell.formula.as_ref());
            let calculates_again = formula.is_some_and(|formula| formula.array.is_none());
            !calculates_again && offered(&book, sheet, at) == *input
        });
        if unchanged {
            return Ok(());
        }
        let input = at.map_or_else(|| input.clone(), |at| typed_into(input, &book, sheet, at));
        drop(book);
        let input = json!({"sheet": sheet, "cell": cell, "input": input});
        session
            .execute("cell.set", input)
            .map(drop)
            .map_err(|_| Failure::Refused)
    }

    fn saved_as(&self) -> Result<Format, Failure> {
        let whole = self.note != Some(Note::ValuesOnly);
        self.format.saved_as().filter(|_| whole).ok_or(Failure::Refused)
    }

    pub fn save(&self) -> Result<Saved, Failure> {
        let format = self.saved_as()?;
        let (written, missing) = self.open.to_bytes(format, &self.original)?;
        Ok(Saved {
            original: Arc::clone(&self.original),
            written,
            format,
            missing,
        })
    }
}

#[cfg(test)]
mod saved_tests;
#[cfg(test)]
mod tests;
