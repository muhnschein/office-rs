// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::columns;
use crate::disk::SaveProblem;
use crate::keeping::Dropped;
use crate::note::{self, Note};
use crate::opendocument;
use crate::pictures::Pictures;
use crate::printed::PrintedPages;
use crate::region::Locale;
use crate::saving::{quietly, Accepted, Saver};
use crate::sheet::loan::Lender;
use crate::sheet::{edit, BookView};
use crate::slides::{self, Deck, SlideStep, SlidesView};
use crate::text::{Passage, TextStep, TextView, Writer};
use crate::view::{Content, View, Written};
use deckcraft_engine::model::Presentation;
use gridcraft_engine::model::Workbook;
use office_core::drafts::Loss;
use office_core::kind::is_not_yet_readable;
use office_core::numbers::single;
use office_core::recent::Stamp;
use office_core::{DocumentKind, Format, Limits};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fmt::Display;
use std::path::Path;
use std::sync::Arc;
use wordcraft_engine::doc::{Block, Document};

const AUTHOR: &str = "Alcedo";
const OTHER_FORMAT: &str = "other format";
const BYTES_PER_PARAGRAPH: u64 = 2048;
const BYTES_PER_LETTER: u64 = 3;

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
    Draft,
    Refused,
}

impl Failure {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NotYet => "not-yet",
            Self::Missing => "missing",
            Self::CardOut => "card-out",
            Self::Unreadable => "unreadable",
            Self::Empty => "empty",
            Self::TooLarge => "too-large",
            Self::Locked => "locked",
            Self::TooOld => "too-old",
            Self::Damaged => "damaged",
            Self::Draft => "draft",
            Self::Refused => "refused",
        }
    }

    fn of_name(name: &str) -> Self {
        if is_not_yet_readable(name) {
            Self::NotYet
        } else {
            Self::Unknown
        }
    }

    fn from_engine(name: &str, message: &str) -> Self {
        let message = message.replace(name, "");
        let says = |words: &[&str]| words.iter().any(|word| message.contains(word));
        if says(&LOCKED) {
            Self::Locked
        } else if says(&TOO_OLD) {
            Self::TooOld
        } else if says(&TOO_LARGE) && !says(&TOO_DEEP) {
            Self::TooLarge
        } else {
            Self::Damaged
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Change {
    Cell {
        page: usize,
        cell: String,
        input: String,
    },
    Lend {
        page: usize,
        cell: String,
        input: String,
    },
    TakeBack,
    Area {
        page: usize,
        area: String,
        tool: String,
        value: String,
    },
    Sheets {
        page: usize,
        tool: String,
        value: String,
    },
    Undo,
    Redo,
    #[serde(skip)]
    Text(TextStep),
    #[serde(skip)]
    Slide(SlideStep),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refusal(pub String);

impl Change {
    fn alters(&self) -> bool {
        match self {
            Self::Cell { .. } | Self::Lend { .. } | Self::Sheets { .. } => true,
            Self::Area { tool, .. } => tool != edit::COPY,
            Self::TakeBack | Self::Undo | Self::Redo => false,
            Self::Text(step) => step.alters(),
            Self::Slide(step) => step.alters(),
        }
    }

    pub(crate) fn keeps_places(&self) -> bool {
        match self {
            Change::Cell { .. } | Change::Lend { .. } => true,
            Change::Area { tool, .. } => edit::keeps_places(tool),
            _ => false,
        }
    }

    pub(crate) fn is_only_a_copy(&self) -> bool {
        matches!(self, Change::Area { tool, .. } if edit::only_copies(tool))
    }

    fn is_typed(&self) -> bool {
        matches!(self, Self::Cell { .. } | Self::Lend { .. } | Self::TakeBack)
    }
}

impl Refusal {
    pub(crate) fn from_engine(error: impl Display) -> Self {
        Self(error.to_string())
    }
}

pub(crate) struct Edited {
    pub bytes: Vec<u8>,
    pub lost: Option<Vec<Loss>>,
}

fn tight(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes.shrink_to_fit();
    bytes
}

enum Open {
    Text(Box<wordcraft_engine::Session>),
    Book(Box<gridcraft_engine::Session>),
    Slides(Box<Deck>),
}

impl Open {
    fn from_bytes(
        name: &str,
        format: Format,
        bytes: &[u8],
        locale: &Locale,
    ) -> Result<(Self, Option<Note>), Failure> {
        look_at(format, bytes)?;
        let failed = |error: &dyn Display| Failure::from_engine(name, &error.to_string());
        Ok(match format.kind() {
            DocumentKind::Text => {
                let document = wordcraft_engine::io::open_bytes(name, bytes).map_err(|e| failed(&e))?;
                let note = note::on_text(&document);
                let mut session = wordcraft_engine::Session::new(document);
                AUTHOR.clone_into(&mut session.author);
                session.view.proofing = false;
                session.prefs.autocorrect.enabled = false;
                session.prefs.paste_adjusts_spacing = false;
                session.clipboard_exports = false;
                session.view.mode = wordcraft_layout::ViewMode::Web;
                (Self::Text(Box::new(session)), note)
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
                session.journal.clear();
                (Self::Book(Box::new(session)), note)
            }
            DocumentKind::Slides => {
                let (slides, damage) =
                    deckcraft_engine::cmd::file::open_checked(name, bytes).map_err(|e| failed(&e))?;
                let note = (!damage.is_empty()).then_some(Note::PartsMissing);
                (Self::Slides(Box::new(Deck::new(slides))), note)
            }
        })
    }

    fn to_bytes(&self, format: Format, original: &[u8]) -> Result<Edited, Failure> {
        let bytes = match self {
            Self::Text(session) if format == Format::Odt => {
                let written = opendocument::save(&session.doc, original).ok_or(Failure::Refused)?;
                return Ok(Edited {
                    lost: Some(written.losses()),
                    bytes: tight(written.bytes),
                });
            }
            Self::Text(session) => wordcraft_engine::io::save_bytes("document.docx", &session.doc).ok(),
            Self::Book(session) => session
                .doc()
                .ok()
                .and_then(|document| gridcraft_engine::io::save_bytes(&document.wb, "document.xlsx").ok()),
            Self::Slides(deck) => deck
                .slides()
                .and_then(|slides| deckcraft_engine::cmd::file::save_bytes(slides, "pptx").ok()),
        };
        Ok(Edited {
            bytes: tight(bytes.ok_or(Failure::Refused)?),
            lost: None,
        })
    }

    fn weight(&self) -> u64 {
        match self {
            Self::Text(session) => session.doc.body.iter().map(|block| weight_of(block)).sum(),
            Self::Slides(deck) => deck.weight(),
            Self::Book(_) => 0,
        }
    }

    fn highest_sheet_id(&self) -> u32 {
        match self {
            Self::Book(session) => edit::book(session).map_or(0, |book| edit::highest_sheet_id(book)),
            Self::Text(_) | Self::Slides(_) => 0,
        }
    }

    fn version(&self) -> Result<Version, Failure> {
        Ok(match self {
            Self::Text(session) => Version::Text(session.rev(), Box::new(session.doc.clone())),
            Self::Book(session) => Version::Book(workbook(session)?),
            Self::Slides(deck) => Version::Slides(presentation(deck)?),
        })
    }

    fn mark(&self) -> Result<Mark, Failure> {
        Ok(match self {
            Self::Text(session) => Mark::Text {
                edits: session.rev(),
                width: session.view.web_width,
            },
            Self::Book(session) => Mark::Book(workbook(session)?),
            Self::Slides(deck) => Mark::Slides {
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
            Self::Text(session) => {
                let layout = session.layout();
                Content::Text(Box::new(TextView::new(session.doc.clone(), layout, pictures)))
            }
            Self::Book(session) => Content::Book(Box::new(BookView::with_pictures(
                workbook(session)?,
                limits.cell_characters,
                before.and_then(Content::decoded).unwrap_or_default(),
            ))),
            Self::Slides(deck) => {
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
            Self::Text(session) => (session.can_undo(), session.can_redo()),
            Self::Book(session) => session.doc().map_or((false, false), |document| {
                (!document.undo.is_empty(), !document.redo.is_empty())
            }),
            Self::Slides(deck) => deck.history(),
        }
    }

    fn run(&mut self, command: &str) -> Result<(), Refusal> {
        match self {
            Self::Text(session) => session
                .run_ime(command, &json!({}))
                .map_err(Refusal::from_engine)?,
            Self::Book(session) => session
                .execute(command, json!({}))
                .map_err(Refusal::from_engine)?,
            Self::Slides(deck) => return deck.run(command),
        };
        Ok(())
    }

    fn book(&mut self) -> Result<&mut gridcraft_engine::Session, Refusal> {
        match self {
            Self::Book(session) => Ok(session),
            Self::Text(_) | Self::Slides(_) => Err(Refusal::default()),
        }
    }
}

fn presentation(deck: &Deck) -> Result<Arc<Presentation>, Failure> {
    deck.slides().cloned().ok_or(Failure::Damaged)
}

pub(crate) fn format_of(name: &str) -> Result<Format, Failure> {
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

fn workbook(session: &gridcraft_engine::Session) -> Result<Arc<Workbook>, Failure> {
    let document = session.doc().ok().ok_or(Failure::Damaged)?;
    Ok(Arc::clone(&document.wb))
}

fn weight_of(block: &Block) -> u64 {
    match block {
        Block::Para(paragraph) => BYTES_PER_LETTER
            .saturating_mul(paragraph.len() as u64)
            .saturating_add(BYTES_PER_PARAGRAPH),
        Block::Table(table) => {
            let cells = table.rows.iter().flat_map(|row| &row.cells);
            let blocks = cells.flat_map(|cell| cell.blocks.iter());
            blocks.map(|block| weight_of(block)).sum()
        }
    }
}

pub fn resave(name: &str, bytes: &[u8]) -> Result<Vec<u8>, Failure> {
    let session = Session::from_bytes(name, bytes, Limits::for_memory(0), &Locale::default())?;
    Ok(session.written(bytes)?.bytes)
}

pub fn view_of(name: &str, bytes: &[u8], limits: Limits) -> Result<View, Failure> {
    let usual = keep::transitional(bytes);
    let bytes = usual.as_deref().unwrap_or(bytes);
    Session::from_bytes(name, bytes, limits, &Locale::default())?.view()
}

pub(crate) struct Session {
    open: Open,
    writer: Writer,
    first_weight: u64,
    saved: Version,
    format: Format,
    note: Option<Note>,
    limits: Limits,
    shown: Option<(Mark, Arc<Content>)>,
    pictures: Option<Arc<Pictures>>,
    revision: u64,
    last_step: u64,
    highest_sheet_id: u32,
    lender: Lender,
    stamp: Option<Stamp>,
    printed: Option<(u64, Arc<PrintedPages>)>,
}

pub(crate) enum Mark {
    Text {
        edits: u64,
        width: f32,
    },
    Book(Arc<Workbook>),
    Slides {
        slides: Arc<Presentation>,
        edited: Option<slides::Edited>,
    },
}

impl Mark {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text { edits, width }, Self::Text { edits: e, width: w }) => {
                edits == e && width.to_bits() == w.to_bits()
            }
            (Self::Book(book), Self::Book(other)) => Arc::ptr_eq(book, other),
            (Self::Slides { slides, edited }, Self::Slides { slides: s, edited: e }) => {
                Arc::ptr_eq(slides, s) && edited == e
            }
            _ => false,
        }
    }

    pub fn same_edit(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text { edits, .. }, Self::Text { edits: other, .. }) => edits == other,
            (Self::Slides { slides, .. }, Self::Slides { slides: other, .. }) => Arc::ptr_eq(slides, other),
            _ => self.same(other),
        }
    }
}

enum Version {
    Text(u64, Box<Document>),
    Book(Arc<Workbook>),
    Slides(Arc<Presentation>),
    Elsewhere,
}

impl Version {
    fn is_of(&mut self, open: &Open) -> bool {
        match (self, open) {
            (Self::Text(edits, saved), Open::Text(session)) => {
                let same = *edits == session.rev() || same_document(saved, &session.doc);
                if same {
                    *edits = session.rev();
                }
                same
            }
            (Self::Book(saved), Open::Book(session)) => session
                .doc()
                .is_ok_and(|document| Arc::ptr_eq(saved, &document.wb)),
            (Self::Slides(saved), Open::Slides(deck)) => {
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
    pub fn from_bytes(name: &str, bytes: &[u8], limits: Limits, locale: &Locale) -> Result<Self, Failure> {
        let format = format_of(name)?;
        let (mut open, note) = Open::from_bytes(name, format, bytes, locale)?;
        if let Open::Slides(deck) = &mut open {
            deck.limit_history(&limits);
        }
        let pictures = match open {
            Open::Text(_) => Some(Pictures::InText),
            Open::Slides(_) | Open::Book(_) => Some(Pictures::in_slides(&limits)),
        };
        Ok(Self {
            first_weight: open.weight(),
            saved: open.version()?,
            highest_sheet_id: open.highest_sheet_id(),
            open,
            lender: Lender::default(),
            writer: Writer::default(),
            format,
            note,
            limits,
            shown: None,
            pictures: pictures.map(Arc::new),
            revision: 0,
            last_step: 0,
            stamp: None,
            printed: None,
        })
    }

    pub fn with_stamp(self, stamp: Stamp) -> Self {
        Self {
            stamp: Some(stamp),
            ..self
        }
    }

    pub fn with_changes(self, original: &[u8]) -> Self {
        let in_file = match self.open {
            Open::Book(_) => keep::highest_sheet_id(original),
            Open::Text(_) | Open::Slides(_) => 0,
        };
        Self {
            saved: Version::Elsewhere,
            highest_sheet_id: self.highest_sheet_id.max(in_file),
            ..self
        }
    }

    pub fn mark(&self) -> Option<Mark> {
        self.open.mark().ok()
    }

    pub fn set_width(&mut self, points: f64) -> bool {
        let Open::Text(session) = &mut self.open else {
            return false;
        };
        let width = single(points);
        let new = width.is_finite() && width > 0.0 && session.view.web_width.to_bits() != width.to_bits();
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
                self.revision = self.revision.saturating_add(1);
                let before = before.as_ref().map(|(_, content)| content.as_ref());
                let pictures = self.pictures.clone();
                Arc::new(self.open.content(self.limits, pictures, self.revision, before)?)
            }
        };
        self.shown = Some((mark, Arc::clone(&content)));
        let (can_undo, can_redo) = match self.open.history() {
            _ if self.lender.has_lent() => (true, false),
            history => history,
        };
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
            counted: self.counted().is_some(),
            stamp: self.stamp,
            note: self.note,
            fixed: !self.is_saved_as_itself(),
            content,
            writing,
        })
    }

    fn counted(&self) -> Option<Arc<PrintedPages>> {
        let (edits, pages) = self.printed.as_ref()?;
        matches!(&self.open, Open::Text(session) if session.rev() == *edits).then(|| Arc::clone(pages))
    }

    pub fn printed_pages(&mut self) -> Option<Arc<PrintedPages>> {
        let Open::Text(session) = &self.open else {
            return None;
        };
        self.counted().or_else(|| {
            let pages = Arc::new(quietly(|| PrintedPages::of(&session.doc)).unwrap_or_default());
            self.printed = Some((session.rev(), Arc::clone(&pages)));
            Some(pages)
        })
    }

    fn saved_as(&self) -> Result<Format, Failure> {
        let whole = self.note != Some(Note::ValuesOnly);
        self.format.saved_as().filter(|_| whole).ok_or(Failure::Refused)
    }

    fn written(&self, original: &[u8]) -> Result<Edited, Failure> {
        self.open.to_bytes(self.saved_as()?, original)
    }

    fn is_saved_as_itself(&self) -> bool {
        self.saved_as() == Ok(self.format)
    }

    pub fn step(&mut self, number: u64, change: &Change) -> Result<(), Refusal> {
        self.last_step = number;
        if change.alters() && !self.is_saved_as_itself() {
            return Err(Refusal(OTHER_FORMAT.to_owned()));
        }
        if !change.is_typed() {
            self.settle();
        }
        match change {
            Change::Cell { page, cell, input } => {
                let entered = self.lender.enter(self.open.book()?, *page, cell, input);
                entered.map_err(Refusal)
            }
            Change::Lend { page, cell, input } => {
                let lent = self.lender.lend(self.open.book()?, *page, cell, input);
                lent.map_err(Refusal)
            }
            Change::TakeBack => self.lender.take_back(self.open.book()?).map_err(Refusal),
            Change::Area {
                page,
                area,
                tool,
                value,
            } => edit::use_tool(self.open.book()?, *page, area, tool, value).map_err(Refusal),
            Change::Sheets { page, tool, value } => {
                edit::change_sheets(self.open.book()?, *page, tool, value, &mut self.highest_sheet_id)
                    .map_err(Refusal)
            }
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

    fn settle(&mut self) {
        if let Open::Book(session) = &mut self.open {
            self.lender.settle(session);
        }
    }

    pub fn copied(&mut self, change: &Change) -> Option<String> {
        match change {
            Change::Area { tool, .. } if edit::copies(tool) => edit::copied(self.open.book().ok()?),
            _ => None,
        }
    }

    fn run(&mut self, command: &str) -> Result<(), Refusal> {
        self.writer.rest();
        self.open.run(command)
    }

    #[must_use]
    pub fn last_step(&self) -> u64 {
        self.last_step
    }

    pub fn save(&mut self, saver: &mut Saver, accepted: &Accepted) -> Result<(), SaveProblem> {
        let grown = self.open.weight().saturating_sub(self.first_weight);
        if !self.is_saved_as_itself() {
            return Err(SaveProblem::Refused);
        }
        if !saver.can_write(self.format, grown) {
            return Err(SaveProblem::Memory);
        }
        let edited = quietly(|| Some((self.written(saver.base()).ok()?, self.open.version().ok()?)));
        let (edited, version) = edited.flatten().ok_or(SaveProblem::Refused)?;
        saver.save(self.last_step, edited, grown, accepted)?;
        self.saved = version;
        self.stamp = Some(saver.stamp());
        self.settle();
        Ok(())
    }

    pub fn save_copy(
        &mut self,
        saver: &mut Saver,
        path: &Path,
        accepted: &Accepted,
    ) -> Result<(), SaveProblem> {
        if self.saved.is_of(&self.open) {
            if let Some(copied) = saver.copy_unchanged(path) {
                return copied;
            }
        }
        let grown = self.open.weight().saturating_sub(self.first_weight);
        if !saver.can_write(self.format, grown) {
            return Err(SaveProblem::Memory);
        }
        let edited = quietly(|| self.written(saver.base()).ok()).flatten();
        saver.save_copy(edited.ok_or(SaveProblem::Refused)?, grown, path, accepted)
    }

    pub fn keep_draft(&mut self, saver: &mut Saver) -> bool {
        if self.saved.is_of(&self.open) {
            return saver.drop_draft(self.last_step, Dropped::LikeTheFile);
        }
        let grown = self.open.weight().saturating_sub(self.first_weight);
        let edited = saver
            .can_write(self.format, grown)
            .then(|| quietly(|| self.written(saver.base()).ok()).flatten());
        edited
            .flatten()
            .is_some_and(|edited| saver.write_draft(self.last_step, &edited))
    }
}

#[cfg(test)]
mod saved_tests;
#[cfg(test)]
mod tests;
