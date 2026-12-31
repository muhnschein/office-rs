// SPDX-License-Identifier: LGPL-2.1-or-later
use super::pixels::{nearest, Pixels};
use gridcraft_engine::model::BorderStyle;

const SOLID: &[u32] = &[];
const SLANT: f64 = 1.0;
const FAR: f64 = 1e12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strand {
    pub low: f64,
    pub high: f64,
    pub side: i8,
    pub shift: f64,
}

pub struct Pen {
    pub width: f64,
    pub strands: Vec<Strand>,
    dashes: &'static [u32],
    unit: f64,
}

impl Pen {
    pub fn of(style: BorderStyle, pixels: &Pixels) -> Self {
        let (units, dashes) = shape(style);
        let width = pixels.size(units);
        let unit = pixels.size(1.0);
        let strands = match style {
            BorderStyle::Double if width >= 3.0 => {
                let thin = unit.min(((width - 1.0) / 2.0).floor());
                vec![strand(0.0, thin, -1, 0.0), strand(width - thin, width, 1, 0.0)]
            }
            BorderStyle::SlantDashDot if width >= 2.0 => {
                let middle = (width / 2.0).floor();
                vec![
                    strand(0.0, middle, 0, 0.0),
                    strand(middle, width, 0, SLANT * unit),
                ]
            }
            _ => vec![strand(0.0, width, 0, 0.0)],
        };
        Self {
            width,
            strands,
            dashes,
            unit,
        }
    }

    pub fn splits(&self) -> bool {
        self.strands.iter().any(|strand| strand.side != 0)
    }

    pub fn thin(&self) -> f64 {
        self.strands
            .first()
            .map_or(self.width, |strand| strand.high - strand.low)
    }

    pub fn marks(&self, from: f64, to: f64, start: f64) -> Vec<(f64, f64)> {
        let near = [from, to, start].iter().all(|place| place.abs() < FAR);
        if !near || to <= from {
            return Vec::new();
        }
        let period = f64::from(self.dashes.iter().sum::<u32>()) * self.unit;
        if period <= 0.0 {
            return vec![(from, to)];
        }
        let mut marks = Vec::new();
        let mut at = start + ((from - start) / period).floor() * period;
        for (i, length) in self.dashes.iter().cycle().enumerate() {
            if at >= to {
                break;
            }
            let end = at + f64::from(*length) * self.unit;
            if i % 2 == 0 && end > from {
                marks.push((at.max(from), end.min(to)));
            }
            at = end;
        }
        marks
    }
}

fn strand(low: f64, high: f64, side: i8, shift: f64) -> Strand {
    Strand {
        low,
        high,
        side,
        shift,
    }
}

fn shape(style: BorderStyle) -> (f64, &'static [u32]) {
    match style {
        BorderStyle::None => (0.0, SOLID),
        BorderStyle::Thin => (1.0, SOLID),
        BorderStyle::Medium => (2.0, SOLID),
        BorderStyle::Thick | BorderStyle::Double => (3.0, SOLID),
        BorderStyle::Hair => (0.5, &[1, 1]),
        BorderStyle::Dotted => (1.0, &[2, 2]),
        BorderStyle::Dashed => (1.0, &[3, 1]),
        BorderStyle::DashDot => (1.0, &[9, 3, 3, 3]),
        BorderStyle::DashDotDot => (1.0, &[9, 3, 3, 3, 3, 3]),
        BorderStyle::MediumDashed => (2.0, &[9, 3]),
        BorderStyle::MediumDashDot => (2.0, &[9, 3, 3, 3]),
        BorderStyle::MediumDashDotDot => (2.0, &[9, 3, 3, 3, 3, 3]),
        BorderStyle::SlantDashDot => (2.0, &[11, 1, 5, 1]),
    }
}

pub fn weight(style: BorderStyle) -> u8 {
    match style {
        BorderStyle::None => 0,
        BorderStyle::Hair => 1,
        BorderStyle::Dotted => 2,
        BorderStyle::DashDotDot => 3,
        BorderStyle::DashDot => 4,
        BorderStyle::Dashed => 5,
        BorderStyle::Thin => 6,
        BorderStyle::MediumDashDotDot => 7,
        BorderStyle::MediumDashDot => 8,
        BorderStyle::SlantDashDot => 9,
        BorderStyle::MediumDashed => 10,
        BorderStyle::Medium => 11,
        BorderStyle::Double => 12,
        BorderStyle::Thick => 13,
    }
}

pub fn span(place: f64, width: f64, first: f64) -> (f64, f64) {
    let low = nearest(place - (width / 2.0).ceil()).max(first);
    (low, low + width)
}
