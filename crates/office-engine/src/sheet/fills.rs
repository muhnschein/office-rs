// SPDX-License-Identifier: LGPL-2.1-or-later
use super::ink::{opaque, Ink};
use super::pixels::{nearest, Pixels};
use gridcraft_engine::cf::CfLook;
use gridcraft_engine::model::{Fill, Gradient, PatternType, Theme};
use kurbo::{Affine, Point, Rect, Vec2};
use std::sync::Arc;
use vello_cpu::color::PremulRgba8;
use vello_cpu::{peniko, Image, ImageSource, Pixmap};

const HATCH_SIDE: u16 = 4;
const FADED: u16 = 85;
const BELOW_ZERO: [u8; 3] = [0xFF, 0, 0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Texture {
    Hatch {
        rows: [u8; 4],
        front: [u8; 3],
        back: [u8; 3],
    },
    Gradient {
        run: Gradient,
        from: [u8; 3],
        to: [u8; 3],
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub from: f64,
    pub to: f64,
    pub colour: [u8; 3],
    pub fades: bool,
    pub axis: bool,
}

pub fn colour(fill: &Fill, theme: &Theme) -> Option<[u8; 3]> {
    if fill.pattern == PatternType::Solid {
        return fill.fg.resolve(theme);
    }
    let share = darkness(fill.pattern)?;
    let (front, back) = colours(fill, theme);
    Some(mixed(front, back, share))
}

fn colours(fill: &Fill, theme: &Theme) -> ([u8; 3], [u8; 3]) {
    let front = fill.fg.resolve(theme).unwrap_or([0; 3]);
    let back = fill.bg.resolve(theme).unwrap_or([255; 3]);
    (front, back)
}

fn mixed(front: [u8; 3], back: [u8; 3], share: u16) -> [u8; 3] {
    let part = |light: u8, share: u16| u16::from(light).saturating_mul(share);
    let mut mixed = front;
    for (light, back) in mixed.iter_mut().zip(back) {
        let both = part(*light, share).saturating_add(part(back, 100_u16.saturating_sub(share)));
        *light = u8::try_from(both.saturating_add(50) / 100).unwrap_or(u8::MAX);
    }
    mixed
}

fn darkness(pattern: PatternType) -> Option<u16> {
    Some(match pattern {
        PatternType::None => return None,
        PatternType::Solid => 100,
        PatternType::Gray75 | PatternType::DarkTrellis => 75,
        PatternType::LightGrid => 44,
        PatternType::LightTrellis => 38,
        PatternType::Gray25
        | PatternType::LightHorizontal
        | PatternType::LightVertical
        | PatternType::LightDown
        | PatternType::LightUp => 25,
        PatternType::Gray125 => 13,
        PatternType::Gray0625 => 6,
        PatternType::Gray50
        | PatternType::DarkHorizontal
        | PatternType::DarkVertical
        | PatternType::DarkDown
        | PatternType::DarkUp
        | PatternType::DarkGrid
        | PatternType::Gradient(_) => 50,
    })
}

fn hatch(pattern: PatternType) -> Option<[u8; 4]> {
    Some(match pattern {
        PatternType::DarkHorizontal => [0b1111, 0b1111, 0, 0],
        PatternType::DarkVertical => [0b1100; 4],
        PatternType::DarkDown => [0b1100, 0b0110, 0b0011, 0b1001],
        PatternType::DarkUp => [0b0011, 0b0110, 0b1100, 0b1001],
        PatternType::DarkGrid => [0b1100, 0b1100, 0b0011, 0b0011],
        PatternType::DarkTrellis => [0b1111, 0b0110, 0b1111, 0b1001],
        PatternType::LightHorizontal => [0b1111, 0, 0, 0],
        PatternType::LightVertical => [0b1000; 4],
        PatternType::LightDown => [0b1000, 0b0100, 0b0010, 0b0001],
        PatternType::LightUp => [0b0001, 0b0010, 0b0100, 0b1000],
        PatternType::LightGrid => [0b1111, 0b1000, 0b1000, 0b1000],
        PatternType::LightTrellis => [0b1000, 0b0101, 0b0010, 0b0101],
        _ => return None,
    })
}

impl Texture {
    pub fn of(fill: &Fill, theme: &Theme) -> Option<Self> {
        let (front, back) = colours(fill, theme);
        if let PatternType::Gradient(run) = fill.pattern {
            return Some(Self::Gradient {
                run,
                from: front,
                to: back,
            });
        }
        hatch(fill.pattern).map(|rows| Self::Hatch { rows, front, back })
    }

    pub fn paint(&self, ink: &mut Ink, pixels: &Pixels, rect: Rect) {
        let seen = rect.intersect(pixels.tile);
        if seen.is_zero_area() {
            return;
        }
        match self {
            Self::Hatch { rows, front, back } => {
                let dot = pixels.size(1.0);
                let placed = Affine::translate(pixels.sheet.to_vec2()).pre_scale(dot);
                ink.painted(&seen, tiles(*rows, *front, *back), placed);
            }
            Self::Gradient { run, from, to } => {
                let (gradient, placed) = gradient(*run, *from, *to, rect);
                ink.painted(&seen, gradient, placed);
            }
        }
    }
}

fn tiles(rows: [u8; 4], front: [u8; 3], back: [u8; 3]) -> Image {
    let dots = rows
        .iter()
        .flat_map(|row| (0..HATCH_SIDE).map(move |column| row & (0b1000 >> column) != 0))
        .map(|dot| if dot { front } else { back })
        .map(|[r, g, b]| PremulRgba8 { r, g, b, a: 255 })
        .collect();
    Image {
        image: ImageSource::Pixmap(Arc::new(Pixmap::from_parts(dots, HATCH_SIDE, HATCH_SIDE))),
        sampler: peniko::ImageSampler::default()
            .with_extend(peniko::Extend::Repeat)
            .with_quality(peniko::ImageQuality::Low),
    }
}

#[allow(clippy::arithmetic_side_effects)]
fn gradient(run: Gradient, from: [u8; 3], to: [u8; 3], rect: Rect) -> (peniko::Gradient, Affine) {
    let (from, to) = (opaque(from), opaque(to));
    let (across, down) = (rect.width() / 2.0, rect.height() / 2.0);
    match run {
        Gradient::Linear { degree, mirrored } => {
            let way = Vec2::from_angle(f64::from(degree).to_radians());
            let reach = way * ((across * way.x).abs() + (down * way.y).abs());
            let line = peniko::Gradient::new_linear(rect.center() - reach, rect.center() + reach);
            let line = if mirrored {
                line.with_stops([from, to, from])
            } else {
                line.with_stops([from, to])
            };
            (line, Affine::IDENTITY)
        }
        Gradient::From { left, top } => {
            let share = |percent: u8| f64::from(percent.min(100)) / 100.0;
            let (left, top) = (share(left), share(top));
            let centre = Vec2::new(rect.x0 + rect.width() * left, rect.y0 + rect.height() * top);
            let reach = (
                rect.width() * left.max(1.0 - left),
                rect.height() * top.max(1.0 - top),
            );
            let round = peniko::Gradient::new_radial(Point::ORIGIN, 1.0).with_stops([from, to]);
            let placed = Affine::translate(centre).pre_scale_non_uniform(reach.0, reach.1);
            (round, placed)
        }
    }
}

impl Bar {
    pub fn of(look: &CfLook) -> Option<Self> {
        let (part, colour, fades) = look.bar?;
        let place = |part: f32| {
            let part = f64::from(part);
            if part.is_finite() {
                part.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let (from, to) = look.bar_axis.unwrap_or((0.0, part));
        Some(Self {
            from: place(from),
            to: place(to),
            colour: if to < from { BELOW_ZERO } else { colour },
            fades,
            axis: look.bar_axis.is_some(),
        })
    }

    pub fn paint(&self, ink: &mut Ink, pixels: &Pixels, room: Rect) {
        let place = |part: f64| nearest(room.x0 + room.width() * part);
        let (from, to) = (place(self.from), place(self.to));
        let bar = Rect::new(from.min(to), room.y0, from.max(to), room.y1).intersect(pixels.tile);
        if self.fades && !bar.is_zero_area() {
            let colours = [opaque(self.colour), opaque(mixed([255; 3], self.colour, FADED))];
            let fade = peniko::Gradient::new_linear((from, bar.y0), (to, bar.y0)).with_stops(colours);
            ink.painted(&bar, fade, Affine::IDENTITY);
        } else {
            ink.rect(bar, opaque(self.colour));
        }
    }

    pub fn axis_place(&self) -> Option<f64> {
        self.axis.then_some(self.from)
    }
}
