// SPDX-License-Identifier: LGPL-2.1-or-later
use super::ink::{opaque, Ink};
use super::look::Look;
use gridcraft_engine::core::CellRef;
use kurbo::Rect;

pub struct Cell {
    pub at: CellRef,
    pub rect: Rect,
    pub look: Look,
    pub merged: bool,
}

impl Cell {
    pub fn paint_ground(&self, ink: &mut Ink) {
        if let Some(fill) = self.look.fill {
            ink.rect(self.rect, opaque(fill));
        }
        if let Some((part, colour)) = self.look.bar {
            let r = self.rect.inset(-2.0);
            let end = r.x0 + r.width() * f64::from(part);
            ink.rect(Rect::new(r.x0, r.y0, end, r.y1), opaque(colour));
        }
    }
}
