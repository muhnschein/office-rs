// SPDX-License-Identifier: LGPL-2.1-or-later
use office_core::numbers::pixels;
use office_core::tiles::{Area, Tile, TILE};
use office_core::DocumentKind;
use office_engine::{Raster, View};
use std::path::Path;

pub const WIDTH: u32 = 1080;
pub const HEIGHT: u32 = 2280;
pub const TEXT_ZOOM: f64 = 44.0 / 11.0;
const SHEET_ZOOM: f64 = 50.0 / (11.0 * 96.0 / 72.0);
const PIXEL: usize = 4;
const PIXELS: usize = (WIDTH * HEIGHT) as usize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub page: usize,
    pub zoom: f64,
    pub top: u32,
    pub tile: Tile,
    pub width: u32,
    pub height: u32,
}

pub fn parts(view: &View, kind: DocumentKind) -> Vec<Part> {
    let first = view.first_page();
    let (pages, zoom) = match kind {
        DocumentKind::Text => (first..first.saturating_add(1), TEXT_ZOOM),
        DocumentKind::Sheet => (first..first.saturating_add(1), SHEET_ZOOM),
        DocumentKind::Slides => (
            first..view.page_count(),
            f64::from(WIDTH) / view.page_size(first).0.max(1.0),
        ),
    };
    let mut top = 0_u32;
    let mut parts = Vec::new();
    for page in pages {
        let room = HEIGHT.saturating_sub(top);
        if room == 0 {
            break;
        }
        let (width, height) = view.page_size(page);
        let paper = Area::new(0.0, 0.0, (width * zoom).ceil(), (height * zoom).ceil());
        parts.extend(tiles(&paper, room).map(|(tile, area)| Part {
            page,
            zoom,
            top,
            tile,
            width: pixels(area.width),
            height: pixels(area.height),
        }));
        top = top.saturating_add(pixels(paper.height));
    }
    parts
}

fn tiles(paper: &Area, room: u32) -> impl Iterator<Item = (Tile, Area)> {
    let paper = *paper;
    let rows = 0..room.div_ceil(TILE);
    rows.flat_map(|row| (0..WIDTH.div_ceil(TILE)).map(move |column| Tile { column, row }))
        .map(move |tile| (tile, tile.area().overlap(&paper)))
        .filter(|(_, area)| !area.is_empty())
}

pub struct Screen {
    rgba: Vec<u8>,
    painted: Vec<bool>,
}

impl Screen {
    pub fn new() -> Self {
        Self {
            rgba: vec![128; PIXELS * PIXEL],
            painted: vec![false; PIXELS],
        }
    }

    pub fn put(&mut self, part: &Part, raster: &Raster) -> bool {
        let left = part.tile.column.saturating_mul(TILE);
        let top = part.tile.row.saturating_mul(TILE).saturating_add(part.top);
        let lines = self.rgba.as_chunks_mut::<PIXEL>().0.chunks_mut(WIDTH as usize);
        let lines = lines.zip(self.painted.chunks_mut(WIDTH as usize));
        for (y, (line, painted)) in (0..raster.height).zip(lines.skip(top as usize)) {
            let places = line.iter_mut().zip(painted).skip(left as usize);
            for (x, (place, painted)) in (0..raster.width).zip(places) {
                if let Some(pixel) = raster.pixel(x, y) {
                    *place = pixel;
                    *painted = true;
                }
            }
        }
        (raster.width, raster.height) == (part.width, part.height)
    }

    pub fn is_blank(&self) -> bool {
        let pixels = self.rgba.as_chunks::<PIXEL>().0.iter().zip(&self.painted);
        let mut painted = pixels.filter(|(_, painted)| **painted).map(|(pixel, _)| pixel);
        let first = painted.next();
        painted.all(|pixel| Some(pixel) == first)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut encoder = png::Encoder::new(std::fs::File::create(path)?, WIDTH, HEIGHT);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header()?.write_image_data(&self.rgba)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use office_core::Limits;
    use office_engine::view_of;

    fn part(top: u32, column: u32) -> Part {
        Part {
            page: 0,
            zoom: 1.0,
            top,
            tile: Tile { column, row: 0 },
            width: 1,
            height: 2,
        }
    }

    fn raster(rgba: [u8; 8]) -> Raster {
        Raster {
            width: 1,
            height: 2,
            rgba: rgba.to_vec(),
        }
    }

    #[test]
    fn one_colour_is_blank_and_two_are_not() {
        let mut screen = Screen::new();
        assert!(screen.is_blank());
        assert!(screen.put(&part(0, 0), &raster([255; 8])));
        assert!(screen.is_blank());
        assert!(screen.put(&part(9, 1), &raster([255, 255, 255, 255, 0, 0, 0, 255])));
        assert!(!screen.is_blank());
    }

    #[test]
    fn a_tile_that_came_back_empty_or_short_is_a_hole() {
        let mut screen = Screen::new();
        assert!(!screen.put(&part(0, 0), &Raster::default()));
        let short = Raster {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        assert!(!screen.put(&part(0, 0), &short));
    }

    #[test]
    fn slides_fill_the_screen_and_a_sheet_shows_only_itself() {
        let open = |name: &str, bytes: &[u8]| view_of(name, bytes, Limits::for_memory(0)).unwrap();
        let talk = open("talk.pptx", include_bytes!("../../../tests/documents/talk.pptx"));
        let pages: Vec<usize> = parts(&talk, DocumentKind::Slides)
            .iter()
            .map(|part| part.page)
            .collect();
        assert!(talk.page_count() > 1);
        assert_eq!(
            (pages.first(), pages.last()),
            (Some(&0), Some(&(talk.page_count() - 1)))
        );
        let budget = open(
            "budget.xlsx",
            include_bytes!("../../../tests/documents/budget.xlsx"),
        );
        assert!(budget.page_count() > 1);
        assert!(parts(&budget, DocumentKind::Sheet)
            .iter()
            .all(|part| part.page == budget.first_page() && part.top == 0));
    }
}
