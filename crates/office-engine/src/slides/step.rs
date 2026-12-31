// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::slides::frame::Blank;
use office_core::tiles::Area;

#[derive(Clone, Debug, PartialEq)]
pub enum SlideStep {
    New,
    Duplicate,
    Hide,
    Delete,
    Move(usize),
    Background(String),
    Type,
    Leave,
}

impl SlideStep {
    pub(crate) fn alters(&self) -> bool {
        !matches!(self, SlideStep::Type | SlideStep::Leave)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnSlide {
    pub page: usize,
    pub revision: u64,
    pub held: bool,
    pub hidden: bool,
    pub background: String,
    pub background_kind: &'static str,
    pub frame: Option<Area>,
    pub blanks: Vec<Blank>,
}
