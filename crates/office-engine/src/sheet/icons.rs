// SPDX-License-Identifier: LGPL-2.1-or-later
use super::cell::Cell;
use super::ink::{opaque, Ink};
use super::row::PIXELS_PER_POINT;
use gridcraft_engine::cf::icon_count;
use gridcraft_engine::model::{HAlign, VAlign};
use kurbo::{Affine, BezPath, Circle, PathEl, Point, Rect, Shape};
use office_core::numbers::real;
use std::f64::consts::{FRAC_PI_2, PI};

const SIDE: f64 = 16.0;
const PER_FONT_SIZE: f64 = 1.1;
const MARGIN: f64 = 2.0;
const TOLERANCE: f64 = 0.05;
const GREEN: [u8; 3] = [0x4C, 0x9F, 0x70];
const YELLOW: [u8; 3] = [0xEA, 0xB3, 0x4D];
const RED: [u8; 3] = [0xD6, 0x55, 0x32];
const PINK: [u8; 3] = [0xEF, 0xA6, 0x9A];
const GREY: [u8; 3] = [0x7F; 3];
const PALE: [u8; 3] = [0xD0; 3];
const BLACK: [u8; 3] = [0x40; 3];
const BLUE: [u8; 3] = [0x3B, 0x7A, 0xC0];
const WHITE: [u8; 3] = [0xFF; 3];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    pub set: String,
    pub index: usize,
}

struct Part {
    path: BezPath,
    colour: [u8; 3],
}

impl Icon {
    fn parts(&self) -> Vec<Part> {
        let count = icon_count(&self.set);
        let index = self.index.min(count.saturating_sub(1));
        let of = |first: &[[u8; 3]], last: [u8; 3]| first.get(index).copied().unwrap_or(last);
        let traffic = of(&[RED, YELLOW], GREEN);
        match self.set.as_str() {
            "3Arrows" | "4Arrows" | "5Arrows" => vec![arrow(index, count, ramp(index, count))],
            "3ArrowsGray" | "4ArrowsGray" | "5ArrowsGray" => vec![arrow(index, count, GREY)],
            "3Flags" => flag(traffic),
            "3TrafficLights2" => framed_light(traffic),
            "3Signs" => vec![sign(index)],
            "3Symbols" => {
                let mut parts = vec![disc(7.0, traffic)];
                parts.extend(symbol(index, 0.62, WHITE));
                parts
            }
            "3Symbols2" => symbol(index, 1.0, traffic),
            "3Stars" => star(index),
            "3Triangles" => vec![triangle(index)],
            "4TrafficLights" => vec![disc(7.0, of(&[BLACK, RED, YELLOW], GREEN))],
            "4RedToBlack" => vec![disc(7.0, of(&[BLACK, GREY, PINK], RED))],
            "4Rating" => columns(index.saturating_add(1)),
            "5Rating" => columns(index),
            "5Quarters" => quarters(index),
            "5Boxes" => boxes(index),
            _ => vec![disc(7.0, ramp(index, count))],
        }
    }

    pub fn paint(&self, ink: &mut Ink, room: Rect) {
        let place = Affine::translate((room.x0, room.y0)).pre_scale(room.width() / SIDE);
        ink.within(place, |ink| {
            for part in self.parts() {
                ink.fill(&part.path, opaque(part.colour));
            }
        });
    }
}

fn ramp(index: usize, count: usize) -> [u8; 3] {
    match index {
        0 => RED,
        _ if index.saturating_add(1) == count => GREEN,
        _ => YELLOW,
    }
}

fn part(shape: impl Shape, colour: [u8; 3]) -> Part {
    Part {
        path: shape.to_path(TOLERANCE),
        colour,
    }
}

fn polygon(points: &[(f64, f64)]) -> BezPath {
    let mut path = BezPath::new();
    for (i, point) in points.iter().enumerate() {
        if i == 0 {
            path.move_to(*point);
        } else {
            path.line_to(*point);
        }
    }
    path.close_path();
    path
}

fn disc(radius: f64, colour: [u8; 3]) -> Part {
    part(Circle::new((8.0, 8.0), radius), colour)
}

fn arrow(index: usize, count: usize, colour: [u8; 3]) -> Part {
    let up = [
        (8.0, 1.0),
        (14.5, 8.0),
        (10.5, 8.0),
        (10.5, 15.0),
        (5.5, 15.0),
        (5.5, 8.0),
        (1.5, 8.0),
    ];
    let steps = match (count, index) {
        (3 | 4, 0) => 4,
        (4, 1) => 3,
        (4, 2) => 1,
        (5, _) => 4_usize.saturating_sub(index),
        (3, 1) => 2,
        _ => 0,
    };
    let turn = Affine::rotate_about(real(steps) * PI / 4.0, Point::new(8.0, 8.0));
    let mut path = polygon(&up);
    path.apply_affine(turn);
    part(path, colour)
}

fn flag(colour: [u8; 3]) -> Vec<Part> {
    vec![
        part(polygon(&[(4.0, 1.5), (14.5, 5.5), (4.0, 9.5)]), colour),
        part(Rect::new(2.5, 1.0, 4.0, 15.0), GREY),
    ]
}

fn framed_light(colour: [u8; 3]) -> Vec<Part> {
    let frame = Rect::new(0.5, 0.5, 15.5, 15.5).to_rounded_rect(2.5);
    vec![part(frame, BLACK), disc(5.5, colour)]
}

fn sign(index: usize) -> Part {
    match index {
        0 => part(polygon(&[(8.0, 0.8), (15.2, 8.0), (8.0, 15.2), (0.8, 8.0)]), RED),
        1 => part(polygon(&[(8.0, 1.5), (15.2, 14.5), (0.8, 14.5)]), YELLOW),
        _ => disc(7.0, GREEN),
    }
}

fn symbol(index: usize, size: f64, colour: [u8; 3]) -> Vec<Part> {
    let cross = [(3.0, 5.0), (5.0, 3.0), (13.0, 11.0), (11.0, 13.0)];
    let check = [
        (1.5, 8.5),
        (3.7, 6.3),
        (6.5, 9.1),
        (12.3, 3.3),
        (14.5, 5.5),
        (6.5, 13.5),
    ];
    let paths = match index {
        0 => vec![polygon(&cross), polygon(&cross.map(|(x, y)| (SIDE - x, y)))],
        1 => vec![
            polygon(&[(6.4, 1.5), (9.6, 1.5), (9.2, 10.0), (6.8, 10.0)]),
            Circle::new((8.0, 12.8), 1.7).to_path(TOLERANCE),
        ],
        _ => vec![polygon(&check)],
    };
    let centre = Point::new(8.0, 8.0);
    paths
        .into_iter()
        .map(|mut path| {
            path.apply_affine(Affine::scale_about(size, centre));
            part(path, colour)
        })
        .collect()
}

fn star_path(radius: f64) -> BezPath {
    let point = |i: usize| {
        let reach = if i.is_multiple_of(2) {
            radius
        } else {
            radius * 0.42
        };
        let turn = real(i) * PI / 5.0 - FRAC_PI_2;
        (8.0 + reach * turn.cos(), 8.6 + reach * turn.sin())
    };
    let points: Vec<(f64, f64)> = (0..10).map(point).collect();
    polygon(&points)
}

fn star(index: usize) -> Vec<Part> {
    let mut parts = vec![part(star_path(8.0), YELLOW)];
    if index == 0 {
        parts.push(part(star_path(5.6), WHITE));
    } else if index == 1 {
        let star = star_path(5.6);
        let right: Vec<(f64, f64)> = star
            .elements()
            .iter()
            .filter_map(PathEl::end_point)
            .map(|point| (point.x.max(8.0), point.y))
            .collect();
        parts.push(part(polygon(&right), WHITE));
    }
    parts
}

fn triangle(index: usize) -> Part {
    match index {
        0 => part(polygon(&[(1.0, 4.0), (15.0, 4.0), (8.0, 13.0)]), RED),
        1 => part(Rect::new(1.0, 6.0, 15.0, 10.0), YELLOW),
        _ => part(polygon(&[(1.0, 12.0), (15.0, 12.0), (8.0, 3.0)]), GREEN),
    }
}

fn columns(filled: usize) -> Vec<Part> {
    (0..4)
        .map(|i| {
            let (x, top) = (1.0 + real(i) * 3.7, 11.0 - real(i) * 3.0);
            let colour = if i < filled { BLUE } else { PALE };
            part(Rect::new(x, top, x + 2.9, 15.0), colour)
        })
        .collect()
}

fn quarters(filled: usize) -> Vec<Part> {
    let mut parts = vec![disc(7.0, BLACK)];
    if filled < 4 {
        let sweep = real(4_usize.saturating_sub(filled)) * FRAC_PI_2;
        let from = real(filled) * FRAC_PI_2 - FRAC_PI_2;
        let rest = Circle::new((8.0, 8.0), 5.8).segment(0.0, from, sweep);
        parts.push(part(rest, WHITE));
    }
    parts
}

fn boxes(filled: usize) -> Vec<Part> {
    [(1.0, 8.5), (8.5, 8.5), (1.0, 1.0), (8.5, 1.0)]
        .into_iter()
        .enumerate()
        .map(|(i, (x, y))| {
            let colour = if i < filled { BLUE } else { PALE };
            part(Rect::new(x, y, x + 6.5, y + 6.5), colour)
        })
        .collect()
}

impl Cell {
    pub fn icon_room(&self) -> f64 {
        self.look.icon.as_ref().map_or(0.0, |_| self.icon_size() + MARGIN)
    }

    fn icon_size(&self) -> f64 {
        let asked = f64::from(self.look.style.font.size) * PIXELS_PER_POINT * PER_FONT_SIZE;
        let most = self.rect.width().min(self.rect.height()) - MARGIN;
        asked.min(most).max(0.0)
    }

    pub fn paint_icon(&self, ink: &mut Ink) {
        let (Some(icon), size) = (&self.look.icon, self.icon_size()) else {
            return;
        };
        if size <= 0.0 {
            return;
        }
        let align = &self.look.style.align;
        let left = match align.h {
            HAlign::Center if self.look.hide_value => self.rect.center().x - size / 2.0,
            HAlign::Right if self.look.hide_value => self.rect.x1 - size - MARGIN,
            _ => self.rect.x0 + MARGIN,
        };
        let top = match align.v {
            VAlign::Top => self.rect.y0 + MARGIN / 2.0,
            VAlign::Bottom => self.rect.y1 - size - MARGIN / 2.0,
            _ => self.rect.center().y - size / 2.0,
        };
        icon.paint(ink, Rect::new(left, top, left + size, top + size));
    }
}
