// SPDX-License-Identifier: LGPL-2.1-or-later
use super::cell::Cell;
use super::ink::{opaque, Ink};
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::model::Sheet;
use kurbo::{BezPath, Rect, Shape};

const BUTTON: f64 = 14.0;
const BUTTON_MARGIN: f64 = 1.5;
const BUTTON_FACE: [u8; 3] = [0xFA; 3];
const BUTTON_EDGE: [u8; 3] = [0xA6; 3];
const BUTTON_SIGN: [u8; 3] = [0x59; 3];
const CORNER: f64 = 6.0;
const NOTE: [u8; 3] = [0xD8, 0x1E, 0x1E];
const THREAD: [u8; 3] = [0x7B, 0x3F, 0xB5];

pub struct Buttons {
    headers: Vec<Header>,
}

struct Header {
    range: RangeRef,
    filtered: Vec<u32>,
}

impl Buttons {
    pub fn near(sheet: &Sheet, seen: RangeRef) -> Self {
        let row = |range: RangeRef| RangeRef::new(range.start, CellRef::new(range.start.row, range.end.col));
        let own = sheet.autofilter.iter().map(|filter| Header {
            range: row(filter.range),
            filtered: filter.criteria.iter().map(|(column, _)| *column).collect(),
        });
        let tables = (sheet.tables.iter())
            .filter(|table| table.filter_button && table.header_row)
            .map(|table| Header {
                range: row(table.range),
                filtered: table.filter.iter().map(|(column, _)| *column).collect(),
            });
        Self {
            headers: own
                .chain(tables)
                .filter(|header| header.range.intersects(&seen))
                .collect(),
        }
    }

    fn at(&self, cell: CellRef) -> Option<bool> {
        let header = self.headers.iter().find(|header| header.range.contains(cell))?;
        let column = cell.col.checked_sub(header.range.start.col)?;
        Some(header.filtered.contains(&column))
    }
}

impl Cell {
    pub fn paint_marks(&self, ink: &mut Ink, sheet: &Sheet, buttons: &Buttons) {
        if let Some((button, filtered)) = self.button(buttons).zip(buttons.at(self.at)) {
            Self::paint_button(ink, button, filtered);
        }
        if let Some(comment) = sheet.comments.get(&self.at) {
            let colour = if comment.threaded { THREAD } else { NOTE };
            let side = CORNER.min(self.rect.width()).min(self.rect.height());
            let (x, y) = (self.rect.x1, self.rect.y0);
            let corner = triangle([(x - side, y), (x, y), (x, y + side)]);
            ink.fill(&corner, opaque(colour));
        }
    }

    pub fn button(&self, buttons: &Buttons) -> Option<Rect> {
        let room = self.rect.inset(-BUTTON_MARGIN);
        let side = BUTTON.min(room.width()).min(room.height());
        let button = Rect::new(room.x1 - side, room.y1 - side, room.x1, room.y1);
        buttons.at(self.at).filter(|_| side > 0.0).map(|_| button)
    }

    fn paint_button(ink: &mut Ink, button: Rect, filtered: bool) {
        let unit = button.width() / BUTTON;
        let rounded = |rect: Rect| rect.to_rounded_rect(2.0 * unit).to_path(0.05);
        ink.fill(&rounded(button), opaque(BUTTON_EDGE));
        ink.fill(&rounded(button.inset(-0.75 * unit)), opaque(BUTTON_FACE));
        let middle = button.center();
        let at = |x: f64, y: f64| (middle.x + x * unit, middle.y + y * unit);
        let sign = triangle([at(-3.5, -2.0), at(3.5, -2.0), at(0.0, 2.5)]);
        ink.fill(&sign, opaque(BUTTON_SIGN));
        if filtered {
            let (from, to) = (at(-0.9, 0.0), at(0.9, 4.5));
            let stem = Rect::new(from.0, from.1, to.0, to.1);
            ink.rect(stem, opaque(BUTTON_SIGN));
        }
    }
}

fn triangle(corners: [(f64, f64); 3]) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(corners[0]);
    path.line_to(corners[1]);
    path.line_to(corners[2]);
    path.close_path();
    path
}
