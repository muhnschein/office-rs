// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::note::Note;
use crate::raster::Raster;
use crate::sheet::BookView;
use crate::slides::SlidesView;
use crate::text::{Spot, TextView};
use office_core::recent::{self, Stamp};
use office_core::tiles::{Area, Tile};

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
    pub reached: (f64, f64),
}

pub(crate) enum Content {
    Text(Box<TextView>),
    Book(Box<BookView>),
    Slides(Box<SlidesView>),
}

pub struct View {
    pub revision: u64,
    pub stamp: Option<Stamp>,
    pub note: Option<Note>,
    pub laid_out_for: Option<f64>,
    content: Content,
}

impl View {
    pub(crate) fn new(
        revision: u64,
        stamp: Option<Stamp>,
        note: Option<Note>,
        laid_out_for: Option<f64>,
        content: Content,
    ) -> View {
        View {
            revision,
            stamp,
            note,
            laid_out_for,
            content,
        }
    }

    pub fn page_count(&self) -> usize {
        match &self.content {
            Content::Text(text) => text.page_count(),
            Content::Book(book) => book.page_count(),
            Content::Slides(slides) => slides.page_count(),
        }
    }

    pub fn first_page(&self) -> usize {
        match &self.content {
            Content::Book(book) => book.first_page(),
            Content::Text(_) | Content::Slides(_) => 0,
        }
    }

    pub fn page_name(&self, page: usize) -> &str {
        match &self.content {
            Content::Book(book) => book.page_name(page),
            Content::Text(_) | Content::Slides(_) => "",
        }
    }

    pub fn page_size(&self, page: usize) -> (f64, f64) {
        match &self.content {
            Content::Text(text) => text.page_size(page),
            Content::Book(book) => book.page_size(page),
            Content::Slides(slides) => slides.page_size(),
        }
    }

    pub fn columns(&self, page: usize, from: f64, to: f64) -> Vec<Line> {
        match &self.content {
            Content::Book(book) => book.columns(page, from, to),
            Content::Text(_) | Content::Slides(_) => Vec::new(),
        }
    }

    pub fn rows(&self, page: usize, from: f64, to: f64) -> Vec<Line> {
        match &self.content {
            Content::Book(book) => book.rows(page, from, to),
            Content::Text(_) | Content::Slides(_) => Vec::new(),
        }
    }

    pub fn place(&self, page: usize, from: (f64, f64), to: (f64, f64)) -> Option<Place> {
        match &self.content {
            Content::Text(text) => text.words(page, from, to),
            Content::Book(book) => book.place(page, to.0, to.1),
            Content::Slides(_) => None,
        }
    }

    pub fn reading(&self, page: usize, x: f64, y: f64) -> recent::Spot {
        let (x, y) = (finite(x), finite(y));
        let spot = match &self.content {
            Content::Text(text) => text.reading(page, y),
            Content::Book(_) | Content::Slides(_) => recent::Spot {
                page,
                x,
                y,
                name: self.page_name(page).to_owned(),
                ..recent::Spot::default()
            },
        };
        recent::Spot {
            pages: self.page_count(),
            ..spot
        }
    }

    pub fn find(&self, spot: &recent::Spot) -> Option<(usize, f64, f64)> {
        let last = self.page_count().checked_sub(1)?;
        if let Content::Book(_) = &self.content {
            let named = |page: &usize| !spot.name.is_empty() && self.page_name(*page) == spot.name;
            if let Some(page) = (0..=last).find(named) {
                return Some((page, spot.x, spot.y));
            }
        }
        if spot.page > last {
            return Some((last, 0.0, 0.0));
        }
        let y = match &self.content {
            Content::Text(text) => text.find(spot),
            Content::Book(_) | Content::Slides(_) => spot.y,
        };
        Some((spot.page, spot.x, y))
    }

    pub fn has_notes(&self, page: usize) -> bool {
        match &self.content {
            Content::Slides(slides) => slides.has_notes(page),
            Content::Text(_) | Content::Book(_) => false,
        }
    }

    pub fn notes(&self, page: usize) -> Vec<String> {
        match &self.content {
            Content::Slides(slides) => slides.notes(page),
            Content::Text(_) | Content::Book(_) => Vec::new(),
        }
    }

    pub fn show_from(&self, page: usize) -> Vec<usize> {
        match &self.content {
            Content::Slides(slides) => slides.show_from(page),
            Content::Text(_) | Content::Book(_) => Vec::new(),
        }
    }

    pub fn spot(&self, page: usize, x: f64, y: f64) -> Option<Spot> {
        match &self.content {
            Content::Text(text) => text.spot(page, x, y),
            Content::Book(_) | Content::Slides(_) => None,
        }
    }

    pub fn point(&self, spot: &Spot) -> Option<(f64, f64)> {
        match &self.content {
            Content::Text(text) => text.point(spot),
            Content::Book(_) | Content::Slides(_) => None,
        }
    }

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
        match &self.content {
            Content::Text(text) => text.paint(page, zoom, &area),
            Content::Book(book) => book.paint(page, zoom, &area),
            Content::Slides(slides) => slides.paint(page, zoom, &area),
        }
    }

    pub fn picture(&self, page: usize, x: f64, y: f64, width: f64) -> Raster {
        let side = f64::from(PICTURE);
        if let Content::Slides(_) = &self.content {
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
            let room = Area::new(0.0, 0.0, wide, f64::from(PICTURE - top));
            picture.put(&self.paint_area(page, zoom, room), SLIDE_GAP, top);
            top = top
                .saturating_add((height * zoom).ceil() as u32)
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
