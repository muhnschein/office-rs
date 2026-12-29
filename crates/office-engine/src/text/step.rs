// SPDX-License-Identifier: LGPL-2.1-or-later
use office_core::tiles::Area;
use office_core::typing::{Edit, Paragraph};
use wordcraft_engine::doc::Pos;

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub(crate) at: Pos,
    pub(crate) caret: Pos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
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
    Erase,
    Format(Format),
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
