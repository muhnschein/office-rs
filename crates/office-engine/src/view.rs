// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::raster::Raster;
use crate::sheet::BookView;
use crate::slides::SlidesView;
use crate::text::TextView;
use office_core::tiles::{Area, Tile};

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
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub name: String,
    pub first: String,
    pub last: String,
    pub cells: u64,
    pub area: Area,
    pub number: String,
}

pub(crate) enum Content {
    Text(Box<TextView>),
    Book(BookView),
    Slides(Box<SlidesView>),
}

pub struct View {
    pub revision: u64,
    content: Content,
}

impl View {
    pub(crate) fn new(revision: u64, content: Content) -> View {
        View { revision, content }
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

    pub fn block(&self, page: usize, from: &str, to: &str) -> Option<Block> {
        self.book()?.block(page, from, to)
    }

    pub fn sum(&self, page: usize, area: &str) -> Option<String> {
        self.book()?.sum(page, area)
    }

    pub fn beside(&self, page: usize, cell: &str, down: i64, right: i64) -> Option<String> {
        self.book()?.beside(page, cell, down, right)
    }

    pub fn locked(&self, page: usize, cell: &str) -> bool {
        self.book().is_some_and(|book| book.locked(page, cell))
    }

    pub fn decimal(&self) -> char {
        self.book().map_or('.', BookView::decimal)
    }

    fn book(&self) -> Option<&BookView> {
        match &self.content {
            Content::Book(book) => Some(book),
            Content::Text(_) | Content::Slides(_) => None,
        }
    }

    pub fn paint(&self, page: usize, zoom: f64, tile: Tile) -> Raster {
        let (width, height) = self.page_size(page);
        let paper = Area::new(0.0, 0.0, (width * zoom).ceil(), (height * zoom).ceil());
        let area = tile.area_on(&paper);
        if area.is_empty() {
            return Raster::default();
        }
        match &self.content {
            Content::Text(text) => text.paint(page, zoom, &area),
            Content::Book(book) => book.paint(page, zoom, &area),
            Content::Slides(slides) => slides.paint(page, zoom, &area),
        }
    }
}
