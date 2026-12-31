// SPDX-License-Identifier: LGPL-2.1-or-later
use super::ink::{opaque, Font, Ink, Line};
use super::script::stretches;
use gridcraft_engine::model::{self, TextRun, Theme, Underline, VertAlign};
use kurbo::{Affine, Rect};
use std::ops::Range;

pub const PIXELS_PER_POINT: f64 = 96.0 / 72.0;
const SMALL_LETTERS: f64 = 0.65;
const RAISED: f64 = 0.35;
const LOWERED: f64 = -0.14;

#[derive(Clone, Copy)]
struct Span<'a> {
    end: usize,
    font: Font<'a>,
    part: f64,
    raise: f64,
    colour: [u8; 3],
    underline: Underline,
    strike: bool,
}

impl<'a> Span<'a> {
    fn new(end: usize, font: &'a model::Font, theme: &Theme) -> Self {
        let size = f64::from(font.size) * PIXELS_PER_POINT;
        let (part, raise) = match font.vert {
            VertAlign::Baseline => (1.0, 0.0),
            VertAlign::Superscript => (SMALL_LETTERS, RAISED),
            VertAlign::Subscript => (SMALL_LETTERS, LOWERED),
        };
        Span {
            end,
            font: Font {
                family: &font.name,
                size: size * part,
                bold: font.bold,
                italic: font.italic,
            },
            part,
            raise: size * raise,
            colour: font.color.resolve(theme).unwrap_or([0; 3]),
            underline: font.underline,
            strike: font.strike,
        }
    }
}

pub struct Words<'a> {
    pub text: &'a str,
    pub backwards: bool,
    spans: Vec<Span<'a>>,
}

impl<'a> Words<'a> {
    pub fn plain(text: &'a str, backwards: bool, font: &'a model::Font, theme: &Theme) -> Self {
        Words {
            text,
            backwards,
            spans: vec![Span::new(text.len(), font, theme)],
        }
    }

    pub fn mixed(
        text: &'a str,
        backwards: bool,
        font: &'a model::Font,
        runs: &'a [TextRun],
        theme: &Theme,
    ) -> Self {
        let mut spans: Vec<Span> = Vec::new();
        let mut end = 0_usize;
        for run in runs.iter().filter(|run| run.bytes > 0) {
            end = text.len().min(end.saturating_add(run.bytes));
            if !text.is_char_boundary(end) {
                return Words::plain(text, backwards, font, theme);
            }
            spans.push(Span::new(end, run.font.as_ref().unwrap_or(font), theme));
            if end == text.len() {
                break;
            }
        }
        if end < text.len() || spans.is_empty() {
            return Words::plain(text, backwards, font, theme);
        }
        Words {
            text,
            backwards,
            spans,
        }
    }

    pub fn coloured(mut self, colour: Option<[u8; 3]>) -> Self {
        if let Some(colour) = colour {
            for span in &mut self.spans {
                span.colour = colour;
            }
        }
        self
    }

    pub fn with<'b>(&'b self, text: &'b str) -> Words<'b> {
        let first = self.spans.first().map(|first| Span {
            end: text.len(),
            ..*first
        });
        Words {
            text,
            backwards: self.backwards,
            spans: first.into_iter().collect(),
        }
    }

    pub fn all(&self) -> Row {
        self.row(0..self.text.len())
    }

    pub fn row(&self, range: Range<usize>) -> Row {
        let mut row = Row::default();
        let text = self.text.get(range.clone()).unwrap_or_default();
        let place = |at: usize| range.start.saturating_add(at);
        for (stretch, backwards) in stretches(text, Some(self.backwards)) {
            let mut parts = self.parts(place(stretch.start)..place(stretch.end));
            if backwards {
                parts.reverse();
            }
            for (part, span) in parts {
                if let Some(text) = self.text.get(part) {
                    row.push(Line::stretch(text, &span.font, backwards), span);
                }
            }
        }
        row
    }

    fn parts(&self, range: Range<usize>) -> Vec<(Range<usize>, &Span<'a>)> {
        let mut start = 0;
        let mut parts = Vec::new();
        for span in &self.spans {
            let part = start.max(range.start)..span.end.min(range.end);
            if part.start < part.end {
                parts.push((part, span));
            }
            start = span.end;
        }
        if parts.is_empty() {
            parts.extend(self.spans.first().map(|span| (range.start..range.start, span)));
        }
        parts
    }
}

struct Piece {
    line: Line,
    x: f64,
    raise: f64,
    colour: [u8; 3],
    underline: Underline,
    strike: bool,
}

#[derive(Default)]
pub struct Row {
    pieces: Vec<Piece>,
    pub width: f64,
    pub up: f64,
    pub down: f64,
}

impl Row {
    fn push(&mut self, line: Line, span: &Span) {
        self.up = self.up.max(line.up / span.part).max(line.up + span.raise);
        self.down = self.down.max(line.down / span.part).max(line.down - span.raise);
        let x = self.width;
        self.width += line.width;
        self.pieces.push(Piece {
            line,
            x,
            raise: span.raise,
            colour: span.colour,
            underline: span.underline,
            strike: span.strike,
        });
    }

    pub fn join(&mut self, other: Self, x: f64) {
        self.up = self.up.max(other.up);
        self.down = self.down.max(other.down);
        self.width = x + other.width;
        self.pieces.extend(other.pieces.into_iter().map(|piece| Piece {
            x: x + piece.x,
            ..piece
        }));
    }

    pub fn height(&self) -> f64 {
        self.up + self.down
    }

    pub fn paint(&self, ink: &mut Ink, at: Affine) {
        ink.within(at, |ink| {
            for piece in &self.pieces {
                piece.paint(ink);
            }
        });
    }
}

impl Piece {
    fn paint(&self, ink: &mut Ink) {
        let colour = opaque(self.colour);
        ink.line(&self.line, Affine::translate((self.x, -self.raise)), colour);
        let mut stroke = |y: f64| {
            let y = y - self.raise;
            ink.rect(Rect::new(self.x, y, self.x + self.line.width, y + 1.0), colour);
        };
        if self.underline != Underline::None {
            stroke(1.5);
        }
        if matches!(self.underline, Underline::Double | Underline::DoubleAccounting) {
            stroke(3.5);
        }
        if self.strike {
            stroke(-self.line.up * 0.3);
        }
    }
}
