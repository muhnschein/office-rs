// SPDX-License-Identifier: LGPL-2.1-or-later
mod borders;
mod cell;
mod deck;
mod drawn;
pub(crate) mod edit;
mod fills;
mod icons;
mod ink;
pub(crate) mod loan;
mod look;
mod marks;
mod objects;
mod pens;
mod pixels;
mod row;
mod script;
mod search;
mod select;
mod shapes;
pub(crate) mod sketch;
mod sorting;
mod words;
mod wrap;

use crate::raster::Raster;
use crate::view::{Line, Place};
use borders::Slots;
use cell::Cell;
use drawn::{Drawing, Object};
use gridcraft_chart::Prim;
use gridcraft_engine::cf::CfCache;
use gridcraft_engine::core::{col_to_letters, CellRef, RangeRef, Value, MAX_COLS, MAX_ROWS};
use gridcraft_engine::model::{
    Anchor, Chart, HAlign, Image, LineIndex, LineInfo, Shape, Sheet, TextRun, Visibility, Workbook,
};
use ink::{opaque, Ink};
use kurbo::{Affine, Rect};
use look::Look;
use marks::Buttons;
use office_core::numbers;
use office_core::tiles::Area;
use pixels::Pixels;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::Hash;
use std::sync::{Arc, Mutex, PoisonError};
use vello_cpu::Pixmap;
use words::{Content, GridLine, Room};

const GRID_LINE: [u8; 3] = [0xD9; 3];
const GRID_LINE_WIDTH: f64 = 0.5;
const SPILL_REACH: u32 = 64;
const BORDER_REACH: f64 = 4.0;
const LEAST_SIZE: f32 = 1.0;
const LEAST_COLUMNS: u32 = 26;
const LEAST_ROWS: u32 = 60;
const SPARE_COLUMNS: u32 = 4;
const SPARE_ROWS: u32 = 20;

struct Axes {
    columns: LineIndex,
    rows: LineIndex,
    column_count: u32,
    row_count: u32,
}

impl Axes {
    fn of(sheet: &Sheet) -> Self {
        let columns = index(&sheet.cols, sheet.default_col_width, MAX_COLS);
        let rows = index(&sheet.rows, sheet.default_row_height, MAX_ROWS);
        let end = sheet.used_range().map_or(CellRef::new(0, 0), |used| used.end);
        let mut axes = Self {
            columns,
            rows,
            column_count: end.col,
            row_count: end.row,
        };
        for anchor in anchors(sheet) {
            let rect = axes.anchored(anchor);
            axes.column_count = axes.column_count.max(axes.columns.at(rect.x1));
            axes.row_count = axes.row_count.max(axes.rows.at(rect.y1));
        }
        axes.column_count = axes
            .column_count
            .saturating_add(1 + SPARE_COLUMNS)
            .clamp(LEAST_COLUMNS, MAX_COLS);
        axes.row_count = axes
            .row_count
            .saturating_add(1 + SPARE_ROWS)
            .clamp(LEAST_ROWS, MAX_ROWS);
        axes
    }

    fn last(&self) -> CellRef {
        CellRef::new(
            self.row_count.saturating_sub(1),
            self.column_count.saturating_sub(1),
        )
    }

    fn rect(&self, range: RangeRef) -> Rect {
        Rect::new(
            self.columns.start(range.start.col),
            self.rows.start(range.start.row),
            self.columns.start(range.end.col.saturating_add(1)),
            self.rows.start(range.end.row.saturating_add(1)),
        )
    }

    fn anchored(&self, anchor: &Anchor) -> Rect {
        let x = self.columns.start(anchor.cell.col) + f64::from(anchor.dx);
        let y = self.rows.start(anchor.cell.row) + f64::from(anchor.dy);
        Rect::new(x, y, x + f64::from(anchor.width), y + f64::from(anchor.height))
    }

    fn seen(&self, area: Rect) -> RangeRef {
        let last = self.last();
        RangeRef::new(
            CellRef::new(self.rows.at(area.y0), self.columns.at(area.x0)),
            CellRef::new(
                self.rows.at(area.y1).min(last.row),
                self.columns.at(area.x1).min(last.col),
            ),
        )
    }
}

fn too_thin(size: f32) -> bool {
    size > 0.0 && size < LEAST_SIZE
}

fn index(custom: &BTreeMap<u32, LineInfo>, default: f32, most: u32) -> LineIndex {
    let default = if too_thin(default) { LEAST_SIZE } else { default };
    let mut custom = Cow::Borrowed(custom);
    if custom.values().any(|line| line.size.is_some_and(too_thin)) {
        for line in custom.to_mut().values_mut() {
            line.size = line
                .size
                .map(|size| if too_thin(size) { LEAST_SIZE } else { size });
        }
    }
    LineIndex::new(&custom, default, most)
}

fn anchors(sheet: &Sheet) -> impl Iterator<Item = &Anchor> {
    let charts = sheet.charts.iter().map(|chart| &chart.anchor);
    let images = sheet.images.iter().map(|image| &image.anchor);
    let shapes = sheet.shapes.iter().map(|shape| &shape.anchor);
    let drawn = sheet.drawn.objects.iter().map(|object| &object.anchor);
    charts.chain(images).chain(shapes).chain(drawn)
}

struct Page {
    index: usize,
    axes: Axes,
    merges: Vec<RangeRef>,
}

type Shared<T, K = (usize, u32)> = Mutex<HashMap<K, Arc<T>>>;
type Picture = (Arc<Vec<u8>>, Option<Arc<Pixmap>>);
pub type Decoded = Arc<Shared<Picture, usize>>;

fn shared<T, K: Eq + Hash>(kept: &Shared<T, K>, key: K, make: impl FnOnce() -> T) -> Arc<T> {
    if let Some(found) = kept.lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
        return Arc::clone(found);
    }
    let fresh = Arc::new(make());
    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(kept.entry(key).or_insert(fresh))
}

pub struct BookView {
    book: Arc<Workbook>,
    pages: Vec<Page>,
    characters: usize,
    charts: Shared<Vec<Prim>>,
    pictures: Decoded,
    drawings: Shared<Option<Drawing>>,
    looks: Mutex<Vec<(usize, CfCache)>>,
}

impl BookView {
    #[cfg(test)]
    pub fn new(book: Arc<Workbook>, characters: usize) -> Self {
        Self::with_pictures(book, characters, Decoded::default())
    }

    pub fn decoded(&self) -> Decoded {
        Arc::clone(&self.pictures)
    }

    pub fn with_pictures(book: Arc<Workbook>, characters: usize, pictures: Decoded) -> Self {
        let visible = |(index, sheet): (usize, &Arc<Sheet>)| {
            (sheet.visibility == Visibility::Visible).then(|| Page {
                index,
                axes: Axes::of(sheet),
                merges: apart(&sheet.merges),
            })
        };
        let pages = book.sheets.iter().enumerate().filter_map(visible).collect();
        Self {
            book,
            pages,
            characters,
            charts: Shared::default(),
            pictures,
            drawings: Shared::default(),
            looks: Mutex::default(),
        }
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn first_page(&self) -> usize {
        let active = self.book.active_sheet.get();
        self.pages
            .iter()
            .position(|page| page.index == active)
            .unwrap_or(0)
    }

    pub fn page_name(&self, page: usize) -> &str {
        self.page(page).map_or("", |(_, sheet)| sheet.name.as_str())
    }

    pub fn page_id(&self, page: usize) -> Option<u64> {
        self.page(page).map(|(_, sheet)| sheet.uid.get())
    }

    pub fn page_size(&self, page: usize) -> (f64, f64) {
        self.page(page).map_or((0.0, 0.0), |(page, _)| {
            let axes = &page.axes;
            (
                axes.columns.start(axes.column_count),
                axes.rows.start(axes.row_count),
            )
        })
    }

    pub fn frozen(&self, page: usize) -> Option<(f64, f64)> {
        let (page, sheet) = self.page(page)?;
        let (rows, columns) = sheet.freeze?;
        let axes = &page.axes;
        Some((
            axes.columns.start(columns.min(axes.column_count)),
            axes.rows.start(rows.min(axes.row_count)),
        ))
    }

    pub fn columns(&self, page: usize, from: f64, to: f64) -> Vec<Line> {
        self.page(page).map_or_else(Vec::new, |(page, _)| {
            let last = page.axes.last().col;
            lines(&page.axes.columns, last, from, to, col_to_letters)
        })
    }

    pub fn rows(&self, page: usize, from: f64, to: f64) -> Vec<Line> {
        self.page(page).map_or_else(Vec::new, |(page, _)| {
            let last = page.axes.last().row;
            lines(&page.axes.rows, last, from, to, |row| {
                (u64::from(row) + 1).to_string()
            })
        })
    }

    pub fn place(&self, page: usize, x: f64, y: f64) -> Option<Place> {
        let (page, sheet) = self.page(page)?;
        let axes = &page.axes;
        let on_paper = (0.0..axes.columns.start(axes.column_count)).contains(&x)
            && (0.0..axes.rows.start(axes.row_count)).contains(&y);
        if !on_paper {
            return None;
        }
        let hit = CellRef::new(axes.rows.at(y), axes.columns.at(x));
        let range = page
            .merges
            .iter()
            .find(|merge| merge.contains(hit))
            .copied()
            .unwrap_or_else(|| RangeRef::new(hit, hit));
        let at = range.start;
        let rect = axes.rect(range);
        Some(Place {
            name: at.to_string(),
            text: gridcraft_engine::display::cell_text(&self.book, sheet, at),
            input: crate::region::offered(&self.book, sheet, at),
            areas: vec![Area::new(rect.x0, rect.y0, rect.width(), rect.height())],
            ..Place::default()
        })
    }

    pub fn paint(&self, page: usize, zoom: f64, area: &Area) -> Raster {
        let view = Affine::translate((-area.x, -area.y)).pre_scale(zoom);
        let side = |length: f64| numbers::pixels(length.ceil());
        let mut ink = Ink::new(side(area.width), side(area.height), view);
        let seen = Rect::new(
            area.x / zoom,
            area.y / zoom,
            area.right() / zoom,
            area.bottom() / zoom,
        );
        ink.rect(seen, opaque([255; 3]));
        if let Some((page, sheet)) = self.page(page) {
            Self::paint_grid(&mut ink, page, sheet, seen);
            self.paint_cells(&mut ink, page, sheet, seen);
            self.paint_objects(&mut ink, page, sheet, seen);
        }
        ink.finish()
    }

    fn page(&self, page: usize) -> Option<(&Page, &Sheet)> {
        let page = self.pages.get(page)?;
        Some((page, self.book.sheet(page.index)?))
    }

    fn paint_grid(ink: &mut Ink, page: &Page, sheet: &Sheet, area: Rect) {
        if !sheet.show_gridlines {
            return;
        }
        let pixels = Pixels::of(ink);
        let (width, tile) = (pixels.size(GRID_LINE_WIDTH), pixels.tile);
        let range = page.axes.seen(area.inflate(1.0 / pixels.zoom, 1.0 / pixels.zoom));
        ink.in_pixels(|ink| {
            for column in page.axes.columns.visible(range.start.col, range.end.col) {
                let x = pixels.x(page.axes.columns.start(column.saturating_add(1)));
                ink.rect(Rect::new(x - width, tile.y0, x, tile.y1), opaque(GRID_LINE));
            }
            for row in page.axes.rows.visible(range.start.row, range.end.row) {
                let y = pixels.y(page.axes.rows.start(row.saturating_add(1)));
                ink.rect(Rect::new(tile.x0, y - width, tile.x1, y), opaque(GRID_LINE));
            }
        });
    }

    fn paint_cells(&self, ink: &mut Ink, page: &Page, sheet: &Sheet, area: Rect) {
        let mut looks = self.take_looks(page.index);
        let pixels = Pixels::of(ink);
        let reach = BORDER_REACH.max(BORDER_REACH / pixels.zoom);
        let range = page.axes.seen(area.inflate(reach, reach));
        let near = merges_near(&page.merges, range);
        let (rows, columns) = (&page.axes.rows, &page.axes.columns);
        let mut slots = Slots::new(
            rows.visible(range.start.row, range.end.row).collect(),
            columns.visible(range.start.col, range.end.col).collect(),
            &near,
        );
        let mut cell = |range: RangeRef, merged: bool| Cell {
            at: range.start,
            rect: page.axes.rect(range),
            look: Look::of(&self.book, page.index, sheet, range.start, &mut looks),
            merged,
        };
        let reaches = |merge: &RangeRef| {
            let level = (merge.start.row..=merge.end.row).contains(&range.start.row)
                || (range.start.row..=range.end.row).contains(&merge.start.row);
            level && !merge.intersects(&range) && self.slanted(sheet, merge.start)
        };
        let mut cells: Vec<Cell> = near
            .iter()
            .filter(|merge| merge.intersects(&range) || reaches(merge))
            .map(|merge| cell(*merge, true))
            .collect();
        for row in page.axes.rows.visible(range.start.row, range.end.row) {
            let across = |merge: &&RangeRef| (merge.start.row..=merge.end.row).contains(&row);
            let here: Vec<&RangeRef> = near.iter().filter(across).collect();
            for column in self.columns_with_ink(page, sheet, row, range) {
                let at = CellRef::new(row, column);
                stop::point();
                if !here.iter().any(|merge| merge.contains(at)) {
                    let cell = cell(RangeRef::new(at, at), false);
                    slots.state(at, cell.look.style.borders);
                    cells.push(cell);
                }
            }
        }
        for outline in slots.merge_outlines(&page.axes) {
            let look = Look::of(&self.book, page.index, sheet, outline.from, &mut looks);
            slots.state_outline(&outline, look.style.borders);
        }
        self.keep_looks(page.index, looks);
        let net = slots.net(&pixels, &page.axes, &self.book.theme);
        let grid = if sheet.show_gridlines {
            pixels.size(GRID_LINE_WIDTH)
        } else {
            0.0
        };
        net.clear_grid(ink, &pixels, grid);
        for cell in &cells {
            cell.paint_ground(ink, &pixels, grid);
            cell.paint_icon(ink);
        }
        let filled: HashSet<CellRef> = cells
            .iter()
            .filter(|cell| cell.look.fill.is_some())
            .map(|cell| cell.at)
            .collect();
        let buttons = Buttons::near(sheet, range);
        for cell in &cells {
            stop::point();
            let value = sheet.value(cell.at);
            if !value.is_empty() {
                let content = Content {
                    book: &self.book,
                    value: &value,
                    runs: self.runs(sheet, cell.at, &value),
                    most: self.characters,
                    mirrored: sheet.right_to_left,
                    button: cell.button(&buttons),
                };
                let room = || {
                    let mut room = self.room_beside(page, sheet, &near, cell.at);
                    if sheet.show_gridlines {
                        let empty = |column: &u32| !filled.contains(&CellRef::new(cell.at.row, *column));
                        let rect = pixels.rect(cell.rect);
                        room.lines = columns
                            .visible(range.start.col, range.end.col)
                            .filter(empty)
                            .map(|column| {
                                let x = columns.start(column.saturating_add(1));
                                let right = pixels.x(x);
                                let pixels = Rect::new(right - grid, rect.y0, right, rect.y1 - grid);
                                GridLine { x, pixels }
                            })
                            .collect();
                    }
                    room
                };
                cell.paint_text(ink, content, &room);
            }
        }
        net.paint(ink, &pixels);
        for cell in &cells {
            cell.paint_diagonals(ink, &pixels, &self.book.theme);
            cell.paint_marks(ink, sheet, &buttons);
        }
    }

    fn paint_objects(&self, ink: &mut Ink, page: &Page, sheet: &Sheet, area: Rect) {
        let axes = &page.axes;
        for sparkline in &sheet.sparklines {
            let rect = axes.rect(RangeRef::new(sparkline.cell, sparkline.cell));
            if rect.overlaps(area) {
                objects::paint_sparkline(ink, &self.book, page.index, sparkline, rect);
            }
        }
        let drawing = shared(&self.drawings, (page.index, 0), || {
            Drawing::of(sheet, |anchor| axes.anchored(anchor))
        });
        let drawing = drawing.as_ref().as_ref();
        let layers = layers(sheet, drawing, |layer| layer.reach(axes).overlaps(area));
        for run in layers.chunk_by(|a, b| a.drawn().is_some() && b.drawn().is_some()) {
            let drawn: Vec<&Object> = run.iter().filter_map(Layer::drawn).collect();
            match (run, drawing) {
                ([Layer::Picture(image)], _) => {
                    self.paint_picture(ink, image, axes.anchored(&image.anchor));
                }
                ([Layer::Chart(chart)], _) => {
                    self.paint_chart(ink, page.index, chart, axes.anchored(&chart.anchor));
                }
                ([Layer::Shape(shape)], _) => {
                    shapes::paint_shape(ink, &self.book, shape, axes.anchored(&shape.anchor));
                }
                (_, Some(drawing)) => drawing.paint(ink, &drawn),
                _ => {}
            }
        }
    }

    fn paint_picture(&self, ink: &mut Ink, image: &Image, rect: Rect) {
        let decode = || {
            let picture = wordcraft_render::decode_pixmap(&image.data).map(Arc::new);
            (Arc::clone(&image.data), picture)
        };
        if let (_, Some(picture)) = shared(&self.pictures, Arc::as_ptr(&image.data).addr(), decode).as_ref() {
            ink.picture(&rect, picture);
        }
    }

    fn paint_chart(&self, ink: &mut Ink, sheet: usize, chart: &Chart, rect: Rect) {
        let parts = shared(&self.charts, (sheet, chart.id), || {
            objects::chart_parts(&self.book, sheet, chart)
        });
        objects::paint_chart(ink, &parts, rect);
    }

    fn columns_with_ink(&self, page: &Page, sheet: &Sheet, row: u32, range: RangeRef) -> Vec<u32> {
        let (first, last) = (range.start.col, range.end.col);
        let columns = &page.axes.columns;
        let filled = |from: u32, to: u32| {
            let filled = sheet
                .cells
                .row(row, from, to)
                .filter(|(_, cell)| !cell.value.is_empty());
            filled.map(|(column, _)| column)
        };
        let slanted = |column: u32| self.slanted(sheet, CellRef::new(row, column));
        let shown = |column: &u32| columns.start(*column) < columns.start(column.saturating_add(1));
        let before: Vec<u32> = filled(first.saturating_sub(SPILL_REACH), first)
            .filter(|column| *column < first)
            .collect();
        let after: Vec<u32> = filled(last, last.saturating_add(SPILL_REACH).min(MAX_COLS - 1))
            .filter(|column| *column > last)
            .collect();
        let (nearest_before, nearest_after) = (before.last().copied(), after.first().copied());
        let reaching = |column: &u32, nearest: Option<u32>| Some(*column) == nearest || slanted(*column);
        let before = before.iter().filter(|column| reaching(column, nearest_before));
        let after = after.iter().filter(|column| reaching(column, nearest_after));
        let near = before.copied().chain(columns.visible(first, last));
        near.chain(after.copied()).filter(shown).collect()
    }

    fn slanted(&self, sheet: &Sheet, at: CellRef) -> bool {
        let turn = self.book.styles.get(sheet.style_id(at)).align.rotation;
        turn != 0 && (-89..90).contains(&turn)
    }

    fn runs(&self, sheet: &Sheet, at: CellRef, value: &Value) -> Option<&[TextRun]> {
        let Value::Text(text) = value else {
            return None;
        };
        let runs = self.book.rich_text.runs(text)?;
        let typed = sheet.cell(at).is_some_and(|cell| cell.formula.is_none());
        typed.then_some(runs)
    }

    fn room_beside(&self, page: &Page, sheet: &Sheet, merges: &[RangeRef], at: CellRef) -> Room {
        let taken = |column: &u32| {
            let next = CellRef::new(at.row, *column);
            sheet.value_ref(next).is_some_and(|value| *value != Value::Empty)
                || merges.iter().any(|merge| merge.contains(next))
        };
        let across = |column: u32| {
            let style = self.book.styles.get(sheet.style_id(CellRef::new(at.row, column)));
            style.align.h == HAlign::CenterAcross
        };
        let end = at.col.saturating_add(SPILL_REACH).min(page.axes.column_count);
        let next = at.col.saturating_add(1);
        let right = (next..end).find(taken).unwrap_or(end);
        let start = at.col.saturating_sub(SPILL_REACH);
        let left = (start..at.col)
            .rev()
            .find(taken)
            .map_or(start, |column| column.saturating_add(1));
        let last = (next..right).find(|column| !across(*column)).unwrap_or(right);
        Room {
            left: page.axes.columns.start(left),
            right: page.axes.columns.start(right),
            across: page.axes.columns.start(last),
            lines: Vec::new(),
        }
    }

    fn take_looks(&self, sheet: usize) -> CfCache {
        let mut looks = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = looks.iter().position(|(index, _)| *index == sheet);
        let kept = kept.map(|at| looks.swap_remove(at).1);
        drop(looks);
        kept.unwrap_or_default()
    }

    fn keep_looks(&self, sheet: usize, cache: CfCache) {
        self.looks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((sheet, cache));
    }
}

enum Layer<'a> {
    Drawn(&'a Object),
    Picture(&'a Image),
    Chart(&'a Chart),
    Shape(&'a Shape),
}

impl<'a> Layer<'a> {
    fn drawn(&self) -> Option<&'a Object> {
        match self {
            Layer::Drawn(object) => Some(object),
            _ => None,
        }
    }

    fn id(&self) -> u32 {
        match self {
            Layer::Drawn(object) => object.id,
            Layer::Picture(image) => image.id,
            Layer::Chart(chart) => chart.id,
            Layer::Shape(shape) => shape.id,
        }
    }

    fn reach(&self, axes: &Axes) -> Rect {
        let rect = match self {
            Layer::Drawn(object) => object.reach,
            Layer::Picture(image) => axes.anchored(&image.anchor),
            Layer::Chart(chart) => axes.anchored(&chart.anchor),
            Layer::Shape(shape) => turned(shape, axes.anchored(&shape.anchor)),
        };
        if rect.is_finite() {
            rect
        } else {
            Rect::ZERO
        }
    }
}

fn layers<'a>(
    sheet: &'a Sheet,
    drawing: Option<&'a Drawing>,
    seen: impl Fn(&Layer) -> bool,
) -> Vec<Layer<'a>> {
    let objects = drawing.iter().flat_map(|drawing| &drawing.objects);
    let mut layers: Vec<Layer> = objects
        .map(Layer::Drawn)
        .chain(sheet.images.iter().map(Layer::Picture))
        .chain(sheet.charts.iter().map(Layer::Chart))
        .chain(sheet.shapes.iter().map(Layer::Shape))
        .filter(seen)
        .collect();
    layers.retain(|layer| match layer {
        Layer::Picture(_) | Layer::Shape(_) => {
            !drawing.is_some_and(|drawing| drawing.replaced.contains(&layer.id()))
        }
        _ => true,
    });
    layers.sort_by_key(Layer::id);
    layers
}

fn lines(index: &LineIndex, last: u32, from: f64, to: f64, name: impl Fn(u32) -> String) -> Vec<Line> {
    index
        .visible(index.at(from), index.at(to).min(last))
        .map(|line| Line {
            name: name(line),
            start: index.start(line),
            size: index.start(line.saturating_add(1)) - index.start(line),
        })
        .collect()
}

fn apart(merges: &[RangeRef]) -> Vec<RangeRef> {
    let mut merges = merges.to_vec();
    merges.sort_by_key(|merge| (merge.start.row, merge.start.col));
    let mut above: BTreeMap<u32, RangeRef> = BTreeMap::new();
    merges.retain(|merge| {
        let beside = |other: &RangeRef| other.end.col >= merge.start.col;
        while let Some((column, other)) = above.range(..=merge.end.col).next_back() {
            let (column, ended) = (*column, other.end.row < merge.start.row);
            if !beside(other) {
                break;
            }
            if !ended {
                return false;
            }
            above.remove(&column);
        }
        above.insert(merge.start.col, *merge);
        true
    });
    merges
}

fn merges_near(merges: &[RangeRef], range: RangeRef) -> Vec<RangeRef> {
    let wide = RangeRef::new(
        CellRef::new(range.start.row, range.start.col.saturating_sub(SPILL_REACH)),
        CellRef::new(range.end.row, range.end.col.saturating_add(SPILL_REACH)),
    );
    let near = merges.iter().filter(|merge| merge.intersects(&wide));
    near.copied().collect()
}

fn turned(shape: &Shape, rect: Rect) -> Rect {
    let turn = Affine::rotate_about(f64::from(shape.rotation).to_radians(), rect.center());
    let edge = shapes::line_width(shape);
    let turned = turn.transform_rect_bbox(rect).inflate(edge, edge);
    if turned.is_finite() {
        turned
    } else {
        Rect::ZERO
    }
}

#[cfg(test)]
mod drawn_tests;
#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod frozen_tests;
#[cfg(test)]
mod loan_tests;
#[cfg(test)]
mod select_tests;
#[cfg(test)]
mod sheets_tests;
#[cfg(test)]
mod sketch_tests;
#[cfg(test)]
mod sorting_tests;
#[cfg(test)]
mod tests;
