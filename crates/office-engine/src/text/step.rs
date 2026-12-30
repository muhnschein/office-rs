// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::slides::SlideSpot;
use office_core::tiles::Area;
use office_core::typing::{Edit, Paragraph};
use std::fmt;
use std::sync::Arc;
use wordcraft_engine::doc::{Document, Pos};

#[derive(Clone, Debug, PartialEq)]
pub enum Spot {
    Text(TextSpot),
    Slide(SlideSpot),
}

#[derive(Clone)]
pub struct TextSpot {
    pub(crate) at: Pos,
    pub(crate) caret: Pos,
    pub(crate) seen: Arc<Document>,
}

impl PartialEq for TextSpot {
    fn eq(&self, other: &TextSpot) -> bool {
        self.at == other.at && self.caret == other.caret && Arc::ptr_eq(&self.seen, &other.seen)
    }
}

impl fmt::Debug for TextSpot {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("TextSpot")
            .field("at", &self.at)
            .field("caret", &self.caret)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Above,
    Below,
    Delete,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Format {
    Bold,
    Italic,
    Underline,
    Bullets,
    Color(String),
    Style(String),
    Size(f32),
    Font(String),
    Align(Align),
    Highlight(String),
    Clear,
    Row(Row),
}

#[derive(Clone, Debug, PartialEq)]
pub enum TextStep {
    Edit(Edit),
    Caret(Spot),
    Word(Spot),
    Stretch(Spot),
    Grab { end: bool },
    Drag(Spot),
    Drop,
    Paste(String),
    Copy(String),
    Cut(String),
    Format(Format),
}

impl TextStep {
    pub(crate) fn alters(&self) -> bool {
        match self {
            TextStep::Edit(edit) => !matches!(edit, Edit::Place(_)),
            TextStep::Paste(_) | TextStep::Cut(_) | TextStep::Format(_) => true,
            TextStep::Caret(_)
            | TextStep::Word(_)
            | TextStep::Stretch(_)
            | TextStep::Grab { .. }
            | TextStep::Drag(_)
            | TextStep::Drop
            | TextStep::Copy(_) => false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub bullets: bool,
    pub color: String,
    pub style: String,
    pub size: f32,
    pub font: String,
    pub align: Option<Align>,
    pub highlight: String,
    pub table: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Writing {
    pub paragraph: Paragraph,
    pub caret: Area,
    pub start: Area,
    pub end: Area,
    pub selecting: bool,
    pub composed: Vec<Area>,
    pub look: Look,
}
