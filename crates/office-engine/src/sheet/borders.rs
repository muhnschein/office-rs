// SPDX-License-Identifier: LGPL-2.1-or-later
use super::cell::Cell;
use super::ink::{opaque, Ink};
use gridcraft_engine::model::{BorderStyle, Workbook};
use kurbo::{Rect, Vec2};

impl Cell {
    pub fn paint_borders(&self, ink: &mut Ink, book: &Workbook) {
        let (borders, r) = (&self.look.style.borders, self.rect);
        for (line, x0, y0, x1, y1) in [
            (&borders.left, r.x0, r.y0, r.x0, r.y1),
            (&borders.right, r.x1, r.y0, r.x1, r.y1),
            (&borders.top, r.x0, r.y0, r.x1, r.y0),
            (&borders.bottom, r.x0, r.y1, r.x1, r.y1),
        ] {
            let colour = opaque(line.color.resolve(&book.theme).unwrap_or([0; 3]));
            for (shift, width) in strokes(line.style) {
                let half = width / 2.0;
                let (dx, dy) = if x0 == x1 { (*shift, 0.0) } else { (0.0, *shift) };
                let stroke = Rect::new(x0 - half, y0 - half, x1 + half, y1 + half);
                ink.rect(stroke + Vec2::new(dx, dy), colour);
            }
        }
    }
}

fn strokes(style: BorderStyle) -> &'static [(f64, f64)] {
    match style {
        BorderStyle::None => &[],
        BorderStyle::Hair => &[(0.0, 0.5)],
        BorderStyle::Medium
        | BorderStyle::MediumDashed
        | BorderStyle::MediumDashDot
        | BorderStyle::MediumDashDotDot => &[(0.0, 2.0)],
        BorderStyle::Thick => &[(0.0, 3.0)],
        BorderStyle::Double => &[(-1.0, 1.0), (1.0, 1.0)],
        _ => &[(0.0, 1.0)],
    }
}
