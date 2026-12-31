// SPDX-License-Identifier: LGPL-2.1-or-later
use super::ink::Ink;
use kurbo::{Affine, Point, Rect};

#[derive(Clone, Copy, Debug)]
pub struct Pixels {
    pub zoom: f64,
    pub sheet: Point,
    pub tile: Rect,
}

impl Pixels {
    pub fn of(ink: &Ink) -> Self {
        let [zoom, _, _, _, left, top] = ink.view.as_coeffs();
        Self {
            zoom,
            sheet: Point::new(left, top),
            tile: ink.bounds(),
        }
    }

    pub fn x(&self, x: f64) -> f64 {
        nearest(x * self.zoom + self.sheet.x)
    }

    pub fn y(&self, y: f64) -> f64 {
        nearest(y * self.zoom + self.sheet.y)
    }

    pub fn rect(&self, rect: Rect) -> Rect {
        Rect::new(self.x(rect.x0), self.y(rect.y0), self.x(rect.x1), self.y(rect.y1))
    }

    pub fn size(&self, units: f64) -> f64 {
        nearest(units * self.zoom).max(1.0)
    }
}

pub fn nearest(place: f64) -> f64 {
    (place + 0.5).floor()
}

impl Ink {
    pub fn in_pixels(&mut self, draw: impl FnOnce(&mut Self)) {
        let view = std::mem::replace(&mut self.view, Affine::IDENTITY);
        draw(self);
        self.view = view;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_falls_on_the_same_pixel_in_every_tile() {
        let shifted = |by: f64| Pixels {
            zoom: 1.5,
            sheet: Point::new(-by, -by),
            tile: Rect::ZERO,
        };
        for step in 0..900 {
            let place = f64::from(step);
            assert!((shifted(0.0).x(place) - (shifted(512.0).x(place) + 512.0)).abs() < 1e-9);
            assert!((shifted(0.0).y(place) - (shifted(1024.0).y(place) + 1024.0)).abs() < 1e-9);
        }
    }
}
