// SPDX-License-Identifier: LGPL-2.1-or-later
use super::ink::{opaque, Ink};
use super::look::Look;
use super::pixels::{nearest, Pixels};
use gridcraft_engine::core::CellRef;
use kurbo::Rect;

const BAR_MARGIN: f64 = 2.0;
const BAR_AXIS: [u8; 3] = [0x59; 3];

pub struct Cell {
    pub at: CellRef,
    pub rect: Rect,
    pub look: Look,
    pub merged: bool,
}

impl Cell {
    pub fn paint_ground(&self, ink: &mut Ink, pixels: &Pixels, grid: f64) {
        let place = pixels.rect(self.rect);
        ink.in_pixels(|ink| {
            if let Some(fill) = self.look.fill {
                let place = Rect::new(place.x0 - grid, place.y0 - grid, place.x1, place.y1);
                match self.look.texture {
                    Some(texture) => texture.paint(ink, pixels, place),
                    None => ink.rect(place.intersect(pixels.tile), opaque(fill)),
                }
            } else if self.merged && grid > 0.0 {
                let inside = Rect::new(place.x0, place.y0, place.x1 - grid, place.y1 - grid);
                ink.rect(inside.intersect(pixels.tile), opaque([255; 3]));
            }
            self.paint_bar(ink, pixels, place);
        });
    }

    fn paint_bar(&self, ink: &mut Ink, pixels: &Pixels, place: Rect) {
        let Some(bar) = &self.look.bar else {
            return;
        };
        let room = place.inset(-pixels.size(BAR_MARGIN));
        if room.width() <= 0.0 || room.height() <= 0.0 {
            return;
        }
        bar.paint(ink, pixels, room);
        if let Some(axis) = bar.axis_place() {
            let x = nearest(room.x0 + room.width() * axis);
            let line = Rect::new(x, place.y0, x + pixels.size(0.5), place.y1);
            ink.rect(line.intersect(pixels.tile), opaque(BAR_AXIS));
        }
    }
}
