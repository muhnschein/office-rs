// SPDX-License-Identifier: LGPL-2.1-or-later
use super::cell::Cell;
use super::ink::{opaque, Ink};
use super::pens::{span, weight, Pen, Strand};
use super::pixels::Pixels;
use super::Axes;
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::model::{BorderLine, BorderStyle, Borders, Theme};
use kurbo::{BezPath, Point, Rect, Vec2};

const SAME_PLACE: f64 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

pub struct Outline {
    pub from: CellRef,
    slot: usize,
    side: Side,
}

pub struct Slots {
    rows: Vec<u32>,
    columns: Vec<u32>,
    merges: Vec<Option<RangeRef>>,
    borders: Vec<Borders>,
}

fn inside(lines: &[u32], first: u32, last: u32) -> std::ops::Range<usize> {
    lines.partition_point(|line| *line < first)..lines.partition_point(|line| *line <= last)
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < SAME_PLACE
}

fn line_of(borders: &mut Borders, side: Side) -> &mut BorderLine {
    match side {
        Side::Left => &mut borders.left,
        Side::Right => &mut borders.right,
        Side::Top => &mut borders.top,
        Side::Bottom => &mut borders.bottom,
    }
}

impl Slots {
    pub fn new(rows: Vec<u32>, columns: Vec<u32>, merges: &[RangeRef]) -> Self {
        let across = columns.len().max(1);
        let count = rows.len().saturating_mul(columns.len());
        let mut slots = Self {
            rows,
            columns,
            merges: vec![None; count],
            borders: vec![Borders::default(); count],
        };
        for merge in merges {
            let rows = inside(&slots.rows, merge.start.row, merge.end.row);
            let columns = inside(&slots.columns, merge.start.col, merge.end.col);
            let covered = slots.merges.chunks_mut(across).skip(rows.start).take(rows.len());
            for slot in covered.filter_map(|row| row.get_mut(columns.clone())).flatten() {
                slot.get_or_insert(*merge);
            }
        }
        slots
    }

    pub fn state(&mut self, at: CellRef, borders: Borders) {
        let row = self.rows.binary_search(&at.row);
        if let (Ok(row), Ok(column)) = (row, self.columns.binary_search(&at.col)) {
            let mut rows = self.borders.chunks_mut(self.columns.len().max(1));
            if let Some(slot) = rows.nth(row).and_then(|row| row.get_mut(column)) {
                *slot = borders;
            }
        }
    }

    fn borders(&self, row: usize, column: usize) -> Option<&Borders> {
        let mut rows = self.borders.chunks(self.columns.len().max(1));
        rows.nth(row)?.get(column)
    }

    pub fn state_outline(&mut self, outline: &Outline, mut borders: Borders) {
        let line = *line_of(&mut borders, outline.side);
        if let Some(slot) = self.borders.get_mut(outline.slot) {
            *line_of(slot, outline.side) = line;
        }
    }

    pub fn merge_outlines(&self, axes: &Axes) -> Vec<Outline> {
        let across = |column: u32| axes.columns.start(column);
        let down = |row: u32| axes.rows.start(row);
        let after_column = |column: u32| across(column.saturating_add(1));
        let after_row = |row: u32| down(row.saturating_add(1));
        let mut outlines = Vec::new();
        let across_row = |row: &u32| {
            let row = *row;
            self.columns.iter().map(move |column| (row, *column))
        };
        let places = self.rows.iter().flat_map(across_row);
        for ((slot, merge), (row, column)) in self.merges.iter().enumerate().zip(places) {
            let Some(RangeRef { start, end }) = *merge else {
                continue;
            };
            for (side, from, on_edge) in [
                (
                    Side::Left,
                    CellRef::new(row, start.col),
                    same(across(start.col), across(column)),
                ),
                (
                    Side::Right,
                    CellRef::new(row, end.col),
                    same(after_column(end.col), after_column(column)),
                ),
                (
                    Side::Top,
                    CellRef::new(start.row, column),
                    same(down(start.row), down(row)),
                ),
                (
                    Side::Bottom,
                    CellRef::new(end.row, column),
                    same(after_row(end.row), after_row(row)),
                ),
            ] {
                if on_edge {
                    outlines.push(Outline { from, slot, side });
                }
            }
        }
        outlines
    }

    pub fn net(&self, pixels: &Pixels, axes: &Axes, theme: &Theme) -> Net {
        let (across, down) = (self.columns.len(), self.rows.len());
        let level = Lines::between(down, across, theme, |edge, segment| {
            let above = edge.checked_sub(1).and_then(|row| self.borders(row, segment));
            let below = self.borders(edge, segment);
            (above.map(|slot| slot.bottom), below.map(|slot| slot.top))
        });
        let upright = Lines::between(across, down, theme, |edge, segment| {
            let before = edge
                .checked_sub(1)
                .and_then(|column| self.borders(segment, column));
            let after = self.borders(segment, edge);
            (before.map(|slot| slot.right), after.map(|slot| slot.left))
        });
        let xs = ends(&self.columns).map(|column| pixels.x(axes.columns.start(column)));
        let ys = ends(&self.rows).map(|row| pixels.y(axes.rows.start(row)));
        Net {
            level,
            upright,
            wide: Along {
                places: xs.collect(),
                sheet: pixels.sheet.x,
                end: pixels.tile.x1,
            },
            high: Along {
                places: ys.collect(),
                sheet: pixels.sheet.y,
                end: pixels.tile.y1,
            },
        }
    }
}

fn ends(lines: &[u32]) -> impl Iterator<Item = u32> + '_ {
    let last = lines.last().map(|line| line.saturating_add(1));
    lines.iter().copied().chain(last)
}

fn upended(rect: Rect) -> Rect {
    Rect::new(rect.y0, rect.x0, rect.y1, rect.x1)
}

pub struct Net {
    level: Lines,
    upright: Lines,
    wide: Along,
    high: Along,
}

impl Net {
    pub fn clear_grid(&self, ink: &mut Ink, pixels: &Pixels, grid: f64) {
        let level = hidden_grid(&self.level, &self.wide, &self.high, grid);
        let upright = hidden_grid(&self.upright, &self.high, &self.wide, grid);
        ink.in_pixels(|ink| {
            for rect in level.chain(upright.map(upended)) {
                ink.rect(rect.intersect(pixels.tile), opaque([255; 3]));
            }
        });
    }

    pub fn paint(&self, ink: &mut Ink, pixels: &Pixels) {
        let mut strokes = strokes(&self.level, &self.upright, &self.wide, &self.high, pixels);
        for stroke in self::strokes(&self.upright, &self.level, &self.high, &self.wide, pixels) {
            strokes.push(Stroke {
                rect: upended(stroke.rect),
                ..stroke
            });
        }
        strokes.sort_by_key(|stroke| stroke.weight);
        ink.in_pixels(|ink| {
            for stroke in &strokes {
                ink.rect(stroke.rect, opaque(stroke.colour));
            }
        });
    }
}

fn hidden_grid<'a>(
    lines: &'a Lines,
    along: &'a Along,
    across: &'a Along,
    grid: f64,
) -> impl Iterator<Item = Rect> + 'a {
    let edges = lines.stated.chunks(lines.segments.max(1)).zip(&across.places);
    edges.flat_map(move |(line, place)| {
        let segments = line.iter().zip(along.places.array_windows());
        segments
            .filter(|(line, _)| line.is_some())
            .map(move |(_, [start, end])| Rect::new(*start, place - grid, *end, *place))
    })
}

#[derive(Clone, Copy)]
struct Edge {
    style: BorderStyle,
    colour: [u8; 3],
}

struct Lines {
    segments: usize,
    stated: Vec<Option<Edge>>,
}

impl Lines {
    fn between(
        cells: usize,
        segments: usize,
        theme: &Theme,
        stated: impl Fn(usize, usize) -> (Option<BorderLine>, Option<BorderLine>),
    ) -> Self {
        let edges = cells.saturating_add(1);
        let mut lines = Vec::with_capacity(edges.saturating_mul(segments));
        for edge in 0..edges {
            for segment in 0..segments {
                let (before, after) = stated(edge, segment);
                lines.push(heavier(before, after).map(|line| Edge {
                    style: line.style,
                    colour: line.color.resolve(theme).unwrap_or([0; 3]),
                }));
            }
        }
        Self {
            segments,
            stated: lines,
        }
    }

    fn at(&self, edge: usize, segment: Option<usize>) -> Option<Edge> {
        let mut edges = self.stated.chunks(self.segments.max(1));
        edges.nth(edge)?.get(segment?).copied().flatten()
    }
}

fn heavier(before: Option<BorderLine>, after: Option<BorderLine>) -> Option<BorderLine> {
    let stated = before.into_iter().chain(after).filter(|line| !line.is_none());
    stated.max_by_key(|line| weight(line.style))
}

struct Along {
    places: Vec<f64>,
    sheet: f64,
    end: f64,
}

struct Stroke {
    weight: u8,
    rect: Rect,
    colour: [u8; 3],
}

struct Junction {
    low: f64,
    high: f64,
    thin: f64,
    split_before: bool,
    split_after: bool,
}

impl Junction {
    fn of(
        crossing: &Lines,
        (edge, place): (usize, f64),
        segment: usize,
        along: &Along,
        pixels: &Pixels,
    ) -> Self {
        let before = crossing.at(edge, segment.checked_sub(1));
        let after = crossing.at(edge, Some(segment));
        let pens = [before, after].map(|line| line.map(|line| Pen::of(line.style, pixels)));
        let widest = pens.iter().flatten().max_by(|a, b| a.width.total_cmp(&b.width));
        let Some(widest) = widest else {
            return Self {
                low: place,
                high: place,
                thin: 0.0,
                split_before: false,
                split_after: false,
            };
        };
        let (low, high) = span(place, widest.width, along.sheet);
        let splits = |pen: &Option<Pen>| widest.splits() && pen.as_ref().is_some_and(Pen::splits);
        Self {
            low,
            high,
            thin: widest.thin(),
            split_before: splits(&pens[0]),
            split_after: splits(&pens[1]),
        }
    }

    fn stops(&self, strand: &Strand) -> bool {
        match strand.side {
            0 => self.split_before && self.split_after,
            side if side < 0 => self.split_before,
            _ => self.split_after,
        }
    }

    fn start(&self, strand: &Strand) -> f64 {
        if self.stops(strand) {
            self.high - self.thin
        } else {
            self.low
        }
    }

    fn end(&self, strand: &Strand) -> f64 {
        if self.stops(strand) {
            self.low + self.thin
        } else {
            self.high
        }
    }
}

fn strokes(lines: &Lines, crossing: &Lines, along: &Along, across: &Along, pixels: &Pixels) -> Vec<Stroke> {
    let mut strokes = Vec::new();
    for (edge, place) in across.places.iter().enumerate() {
        for (segment, [from, to]) in along.places.array_windows().enumerate() {
            let Some(line) = lines.at(edge, Some(segment)) else {
                continue;
            };
            let pen = Pen::of(line.style, pixels);
            let (low, _) = span(*place, pen.width, across.sheet);
            if low >= across.end || low + pen.width <= 0.0 {
                continue;
            }
            let start = Junction::of(crossing, (segment, *from), edge, along, pixels);
            let end = Junction::of(crossing, (segment.saturating_add(1), *to), edge, along, pixels);
            for strand in &pen.strands {
                let from = start.start(strand).max(0.0);
                let to = end.end(strand).min(along.end);
                for (from, to) in pen.marks(from, to, along.sheet - strand.shift) {
                    strokes.push(Stroke {
                        weight: weight(line.style),
                        rect: Rect::new(from, low + strand.low, to, low + strand.high),
                        colour: line.colour,
                    });
                }
            }
        }
    }
    strokes
}

impl Cell {
    pub fn paint_diagonals(&self, ink: &mut Ink, pixels: &Pixels, theme: &Theme) {
        let borders = &self.look.style.borders;
        let place = pixels.rect(self.rect);
        for (line, from, to) in [
            (&borders.diag_down, (place.x0, place.y0), (place.x1, place.y1)),
            (&borders.diag_up, (place.x0, place.y1), (place.x1, place.y0)),
        ] {
            if line.is_none() || place.is_zero_area() {
                continue;
            }
            let path = slanted(from.into(), to.into(), &Pen::of(line.style, pixels), pixels.tile);
            let colour = opaque(line.color.resolve(theme).unwrap_or([0; 3]));
            ink.in_pixels(|ink| {
                ink.clipped(&place.intersect(pixels.tile), |ink| ink.fill(&path, colour));
            });
        }
    }
}

#[allow(clippy::arithmetic_side_effects)]
fn slanted(from: Point, to: Point, pen: &Pen, tile: Rect) -> BezPath {
    let length = from.distance(to);
    let way = (to - from) / length;
    let aside = Vec2::new(-way.y, way.x);
    let mut path = BezPath::new();
    let Some((first, last)) = reach(from, way, length, tile.inflate(pen.width, pen.width)) else {
        return path;
    };
    for strand in &pen.strands {
        let (low, high) = (
            aside * (strand.low - pen.width / 2.0),
            aside * (strand.high - pen.width / 2.0),
        );
        for (start, end) in pen.marks(first, last, -strand.shift) {
            let (start, end) = (from + way * start, from + way * end);
            path.move_to(start + low);
            path.line_to(end + low);
            path.line_to(end + high);
            path.line_to(start + high);
            path.close_path();
        }
    }
    path
}

fn reach(from: Point, way: Vec2, length: f64, area: Rect) -> Option<(f64, f64)> {
    let mut seen = (0.0_f64, length);
    for (start, step, low, high) in [
        (from.x, way.x, area.x0, area.x1),
        (from.y, way.y, area.y0, area.y1),
    ] {
        if step.abs() < f64::EPSILON {
            continue;
        }
        let (a, b) = ((low - start) / step, (high - start) / step);
        seen = (seen.0.max(a.min(b)), seen.1.min(a.max(b)));
    }
    (seen.0 < seen.1).then_some(seen)
}
