// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::note::Note;
use crate::raster::Raster;
use crate::search::{Found, Search};
use crate::sheet::edit::sheet_name_problem;
use crate::sheet::{BookView, Decoded};
use crate::slides::{OnSlide, SlidePassage, SlidesView};
use crate::text::{Mark, Passage, Spot, Target, TextView, Title, Writing};
use office_core::numbers::pixels;
use office_core::recent::{self, Stamp};
use office_core::search::Query;
use office_core::tiles::{Area, Tile};
use std::fmt;
use std::sync::Arc;

pub const PICTURE: u32 = 1080;
const SLIDE_GAP: u32 = 40;
const PAPER: [u8; 4] = [255; 4];
const DESK: [u8; 4] = [200, 212, 214, 255];

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub name: String,
    pub start: f64,
    pub size: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub name: String,
    pub text: String,
    pub input: String,
    pub areas: Vec<Area>,
    pub turned: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub name: String,
    pub first: String,
    pub last: String,
    pub cells: u64,
    pub area: Area,
    pub number: String,
    pub bold: bool,
    pub rows: u32,
    pub column_width: f64,
}

pub(crate) enum Content {
    Text(Box<TextView>),
    Book(Box<BookView>),
    Slides(Box<SlidesView>),
}

pub(crate) enum Written {
    Nowhere,
    Text(Box<Passage>),
    Slide(Box<SlidePassage>),
}

#[allow(clippy::struct_excessive_bools)]
pub struct View {
    pub revision: u64,
    pub stamp: Option<Stamp>,
    pub note: Option<Note>,
    pub fixed: bool,
    pub last_step: u64,
    pub can_undo: bool,
    pub can_redo: bool,
    pub unsaved: bool,
    pub counted: bool,
    pub(crate) content: Arc<Content>,
    pub(crate) writing: Written,
}

impl fmt::Debug for View {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("View")
            .field("revision", &self.revision)
            .field("last_step", &self.last_step)
            .finish_non_exhaustive()
    }
}

impl Content {
    pub fn decoded(&self) -> Option<Decoded> {
        match self {
            Self::Book(book) => Some(book.decoded()),
            Self::Text(_) | Self::Slides(_) => None,
        }
    }
}

impl View {
    #[must_use]
    pub fn page_count(&self) -> usize {
        match self.content.as_ref() {
            Content::Text(text) => text.page_count(),
            Content::Book(book) => book.page_count(),
            Content::Slides(slides) => slides.page_count(),
        }
    }

    #[must_use]
    pub fn first_page(&self) -> usize {
        match self.content.as_ref() {
            Content::Book(book) => book.first_page(),
            Content::Text(_) | Content::Slides(_) => 0,
        }
    }

    #[must_use]
    pub fn page_name(&self, page: usize) -> &str {
        match self.content.as_ref() {
            Content::Book(book) => book.page_name(page),
            Content::Slides(slides) => slides.page_name(page),
            Content::Text(_) => "",
        }
    }

    #[must_use]
    pub fn page_id(&self, page: usize) -> Option<u64> {
        self.book()?.page_id(page)
    }

    #[must_use]
    pub fn sheet_name_problem(&self, page: usize, name: &str) -> &'static str {
        self.book()
            .map_or("", |book| sheet_name_problem(book.workbook(), page, name))
    }

    #[must_use]
    pub fn page_size(&self, page: usize) -> (f64, f64) {
        match self.content.as_ref() {
            Content::Text(text) => text.page_size(page),
            Content::Book(book) => book.page_size(page),
            Content::Slides(slides) => slides.page_size(),
        }
    }

    #[must_use]
    pub fn frozen(&self, page: usize) -> Option<(f64, f64)> {
        self.book()?.frozen(page)
    }

    #[must_use]
    pub fn columns(&self, page: usize, from: f64, to: f64) -> Vec<Line> {
        match self.content.as_ref() {
            Content::Book(book) => book.columns(page, from, to),
            Content::Text(_) | Content::Slides(_) => Vec::new(),
        }
    }

    #[must_use]
    pub fn rows(&self, page: usize, from: f64, to: f64) -> Vec<Line> {
        match self.content.as_ref() {
            Content::Book(book) => book.rows(page, from, to),
            Content::Text(_) | Content::Slides(_) => Vec::new(),
        }
    }

    #[must_use]
    pub fn place(&self, page: usize, from: (f64, f64), to: (f64, f64)) -> Option<Place> {
        match self.content.as_ref() {
            Content::Text(text) => text.words(page, from, to),
            Content::Book(book) => book.place(page, to.0, to.1),
            Content::Slides(_) => None,
        }
    }

    #[must_use]
    pub fn reading(&self, page: usize, x: f64, y: f64) -> recent::Spot {
        let (x, y) = (finite(x), finite(y));
        let spot = match self.content.as_ref() {
            Content::Text(text) => text.reading(page, y),
            Content::Book(book) => recent::Spot {
                page,
                x,
                y,
                name: book.page_name(page).to_owned(),
                ..recent::Spot::default()
            },
            Content::Slides(_) => recent::Spot {
                page,
                x,
                y,
                ..recent::Spot::default()
            },
        };
        recent::Spot {
            pages: self.page_count(),
            ..spot
        }
    }

    #[must_use]
    pub fn find(&self, spot: &recent::Spot) -> Option<(usize, f64, f64)> {
        let last = self.page_count().checked_sub(1)?;
        if let Content::Book(_) = self.content.as_ref() {
            let named = |page: &usize| !spot.name.is_empty() && self.page_name(*page) == spot.name;
            if let Some(page) = (0..=last).find(named) {
                return Some((page, spot.x, spot.y));
            }
        }
        if spot.page > last {
            return Some((last, 0.0, 0.0));
        }
        let y = match self.content.as_ref() {
            Content::Text(text) => text.find(spot),
            Content::Book(_) | Content::Slides(_) => spot.y,
        };
        Some((spot.page, spot.x, y))
    }

    #[must_use]
    pub fn has_notes(&self, page: usize) -> bool {
        match self.content.as_ref() {
            Content::Slides(slides) => slides.has_notes(page),
            Content::Text(_) | Content::Book(_) => false,
        }
    }

    #[must_use]
    pub fn notes(&self, page: usize) -> Vec<String> {
        match self.content.as_ref() {
            Content::Slides(slides) => slides.notes(page),
            Content::Text(_) | Content::Book(_) => Vec::new(),
        }
    }

    #[must_use]
    pub fn show_from(&self, page: usize) -> Vec<usize> {
        match self.content.as_ref() {
            Content::Slides(slides) => slides.show_from(page),
            Content::Text(_) | Content::Book(_) => Vec::new(),
        }
    }

    #[must_use]
    pub fn mark(&self, page: usize, x: f64, y: f64) -> Option<Mark> {
        match self.content.as_ref() {
            Content::Text(text) => text.mark(page, x, y),
            Content::Book(_) | Content::Slides(_) => None,
        }
    }

    #[must_use]
    pub fn point(&self, mark: &Mark) -> Option<(f64, f64)> {
        match self.content.as_ref() {
            Content::Text(text) => text.point(mark),
            Content::Book(_) | Content::Slides(_) => None,
        }
    }

    #[must_use]
    pub fn target(&self, page: usize, at: (f64, f64), reach: f64) -> Option<(Target, Mark)> {
        self.wrapped_text()?.target(page, at, reach)
    }

    #[must_use]
    pub fn bookmark(&self, name: &str) -> Option<Mark> {
        self.wrapped_text()?.bookmark(name)
    }

    pub fn shown_at(&self, mark: &Mark) -> Vec<Area> {
        self.wrapped_text()
            .map_or_else(Vec::new, |text| text.shown_at(mark))
    }

    #[must_use]
    pub fn title_in_view(&self, y: f64) -> Option<String> {
        self.wrapped_text()?.title_in_view(finite(y))
    }

    pub fn titles(&self) -> Vec<Title> {
        self.wrapped_text().map_or_else(Vec::new, TextView::titles)
    }

    #[must_use]
    pub fn title_above(&self, mark: &Mark) -> &str {
        self.wrapped_text().map_or("", |text| text.title_above(mark))
    }

    fn wrapped_text(&self) -> Option<&TextView> {
        match self.content.as_ref() {
            Content::Text(text) => Some(text),
            Content::Book(_) | Content::Slides(_) => None,
        }
    }

    #[must_use]
    pub fn search(&self, query: &Query) -> Found {
        let mut search = Search::of(query);
        match self.content.as_ref() {
            Content::Text(text) => text.search(&mut search),
            Content::Book(book) => book.search(&mut search),
            Content::Slides(slides) => slides.search(&mut search),
        }
        search.found
    }

    #[must_use]
    pub fn page_revision(&self, page: usize) -> u64 {
        match self.content.as_ref() {
            Content::Slides(slides) => slides.page_revision(page),
            Content::Text(_) | Content::Book(_) => self.revision,
        }
    }

    #[must_use]
    pub fn is_hidden(&self, page: usize) -> bool {
        match self.content.as_ref() {
            Content::Slides(slides) => slides.is_hidden(page),
            Content::Text(_) | Content::Book(_) => false,
        }
    }

    #[must_use]
    pub fn writing(&self) -> Option<&Writing> {
        match &self.writing {
            Written::Nowhere => None,
            Written::Text(passage) => Some(passage.writing()),
            Written::Slide(passage) => Some(passage.writing()),
        }
    }

    #[must_use]
    pub fn on_slide(&self) -> Option<&OnSlide> {
        match &self.writing {
            Written::Slide(passage) => Some(passage.slide()),
            Written::Nowhere | Written::Text(_) => None,
        }
    }

    pub fn spot(&self, page: usize, x: f64, y: f64) -> Option<Spot> {
        match (self.content.as_ref(), &self.writing) {
            (Content::Text(text), Written::Text(passage)) => passage.spot(text, page, (x, y)).map(Spot::Text),
            (Content::Slides(slides), Written::Slide(passage)) => {
                Some(Spot::Slide(passage.spot(slides.slides(), page, (x, y))))
            }
            _ => None,
        }
    }

    pub fn reach(&self, page: usize, x: f64, y: f64) -> Option<Spot> {
        match (self.content.as_ref(), &self.writing) {
            (Content::Text(text), Written::Text(passage)) => {
                passage.reach(text, page, (x, y)).map(Spot::Text)
            }
            _ => self.spot(page, x, y),
        }
    }

    #[must_use]
    pub fn marks(&self, from: f64, to: f64) -> Vec<Area> {
        match (self.content.as_ref(), &self.writing) {
            (Content::Text(text), Written::Text(passage)) => passage.marks(text, from, to),
            (_, Written::Slide(passage)) => passage.marks().to_vec(),
            _ => Vec::new(),
        }
    }

    #[must_use]
    pub fn selected_text(&self) -> String {
        match (self.content.as_ref(), &self.writing) {
            (Content::Text(text), Written::Text(passage)) => passage.selected_text(text),
            (_, Written::Slide(passage)) => passage.selected_text().to_owned(),
            _ => String::new(),
        }
    }

    #[must_use]
    pub fn styles(&self) -> Vec<(String, String)> {
        match self.content.as_ref() {
            Content::Text(text) => text.styles(),
            Content::Book(_) | Content::Slides(_) => Vec::new(),
        }
    }

    #[must_use]
    pub fn block(&self, page: usize, from: &str, to: &str) -> Option<Block> {
        self.book()?.block(page, from, to)
    }

    #[must_use]
    pub fn sum(&self, page: usize, area: &str) -> Option<String> {
        self.book()?.sum(page, area)
    }

    #[must_use]
    pub fn beside(&self, page: usize, cell: &str, down: i64, right: i64) -> Option<String> {
        self.book()?.beside(page, cell, down, right)
    }

    #[must_use]
    pub fn locked(&self, page: usize, cell: &str) -> bool {
        self.book().is_some_and(|book| book.locked(page, cell))
    }

    #[must_use]
    pub fn keeps_text(&self, page: usize, cell: &str) -> bool {
        self.book().is_some_and(|book| book.keeps_text(page, cell))
    }

    pub fn decimal(&self) -> char {
        self.book().map_or('.', BookView::decimal)
    }

    pub(crate) fn book(&self) -> Option<&BookView> {
        match &*self.content {
            Content::Book(book) => Some(book),
            Content::Text(_) | Content::Slides(_) => None,
        }
    }

    #[must_use]
    pub fn paint(&self, page: usize, zoom: f64, tile: Tile) -> Raster {
        self.paint_area(page, zoom, tile.area())
    }

    fn paint_area(&self, page: usize, zoom: f64, area: Area) -> Raster {
        let (width, height) = self.page_size(page);
        let paper = Area::new(0.0, 0.0, (width * zoom).ceil(), (height * zoom).ceil());
        let area = area.overlap(&paper);
        if area.is_empty() {
            return Raster::default();
        }
        match self.content.as_ref() {
            Content::Text(text) => text.paint(page, zoom, &area),
            Content::Book(book) => book.paint(page, zoom, &area),
            Content::Slides(slides) => slides.paint(page, zoom, &area),
        }
    }

    #[must_use]
    pub fn picture(&self, page: usize, x: f64, y: f64, width: f64) -> Raster {
        let side = f64::from(PICTURE);
        if let Content::Slides(_) = self.content.as_ref() {
            return self.picture_of_slides(page);
        }
        let mut picture = Raster::filled(PICTURE, PICTURE, PAPER);
        let zoom = side / width;
        if zoom.is_finite() && zoom > 0.0 {
            let (left, top) = (
                (finite(x).max(0.0) * zoom).floor(),
                (finite(y).max(0.0) * zoom).floor(),
            );
            picture.put(
                &self.paint_area(page, zoom, Area::new(left, top, side, side)),
                0,
                0,
            );
        }
        picture
    }

    fn picture_of_slides(&self, first: usize) -> Raster {
        let mut picture = Raster::filled(PICTURE, PICTURE, DESK);
        let (width, height) = self.page_size(first);
        let wide = f64::from(PICTURE - 2 * SLIDE_GAP);
        let zoom = wide / width;
        let mut top = SLIDE_GAP;
        for page in first..self.page_count() {
            if top >= PICTURE || !zoom.is_finite() {
                break;
            }
            let room = Area::new(0.0, 0.0, wide, f64::from(PICTURE.saturating_sub(top)));
            picture.put(&self.paint_area(page, zoom, room), SLIDE_GAP, top);
            top = top
                .saturating_add(pixels((height * zoom).ceil()))
                .saturating_add(SLIDE_GAP);
        }
        picture
    }
}

fn finite(number: f64) -> f64 {
    if number.is_finite() {
        number
    } else {
        0.0
    }
}
