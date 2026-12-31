// SPDX-License-Identifier: LGPL-2.1-or-later
use super::fields::{DrawnFields, PageFields};
use deckcraft_engine::geom::{group_child_affine, Affine, Point, Rect};
use deckcraft_engine::model::resolve::{self, Ctx};
use deckcraft_engine::model::table::Cell as TableCell;
use deckcraft_engine::model::text::{Paragraph, RunKind, TextBody};
use deckcraft_engine::model::{PhType, Presentation, Shape, ShapeId, ShapeKind, Slide, Table};
use deckcraft_engine::render::{
    shape_geometry, table_cell_body, table_cell_rects, table_row_heights, text_transform,
};
use deckcraft_text::{layout, Affinity, Fields, NoFields, Opts, Pos, TextLayout};
use office_core::search::Letters;
use office_core::tiles::Area;
use std::ops::Range;

const DEEPEST_GROUP: usize = 32;
const RIGHT_ANGLES: f64 = 1e-6;

pub type Place = (usize, usize);
type CellPlace = Option<(usize, usize, Rect)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextBox {
    pub shape: ShapeId,
    pub cell: Option<(usize, usize)>,
}

pub struct Stage<'a> {
    pub ctx: Ctx<'a>,
    fields: PageFields,
    all: Vec<Placed<'a>>,
}

struct Placed<'a> {
    shape: &'a Shape,
    to_slide: Affine,
    width: f64,
    height: f64,
    grouped: bool,
    locked: bool,
}

pub struct Frame {
    pub text_box: TextBox,
    pub shape: Shape,
    pub body: TextBody,
    pub area: Area,
    layout: TextLayout,
    fields: DrawnFields,
    to_slide: Affine,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Blank {
    pub area: Area,
    pub kind: &'static str,
}

pub fn first_text_box(deck: &Presentation, page: usize) -> Option<TextBox> {
    let slide = deck.slides.get(page)?;
    let first = slide
        .shapes
        .iter()
        .find(|shape| !shape.locked && holds_words(shape))?;
    Some(TextBox {
        shape: first.id,
        cell: None,
    })
}

fn blank_name(kind: PhType) -> &'static str {
    match kind {
        PhType::Title | PhType::CtrTitle => "title",
        PhType::SubTitle => "subtitle",
        _ => "text",
    }
}

impl<'a> Stage<'a> {
    pub fn of(deck: &'a Presentation, page: usize) -> Option<Self> {
        let slide: &'a Slide = deck.slides.get(page)?;
        let ctx = Ctx::for_slide(deck, slide)?;
        let mut all = Vec::new();
        let above = Above {
            to_slide: Affine::IDENTITY,
            depth: 0,
            locked: false,
        };
        place(&ctx, &slide.shapes, &above, &mut all);
        let fields = PageFields::of(deck, page);
        Some(Stage { ctx, fields, all })
    }

    pub fn blanks(&self, edited: Option<ShapeId>) -> Vec<Blank> {
        let waiting = |placed: &&Placed| edited != Some(placed.shape.id) && placed.takes_words();
        let empty = self
            .all
            .iter()
            .filter(waiting)
            .filter(|placed| !has_text(placed.shape));
        let blank = |placed: &Placed| {
            let kind = placed.shape.ph_type()?;
            let (parent, _) = resolve::parents(&self.ctx, placed.shape);
            let holder = parent.and_then(|parent| parent.ph.as_ref());
            let own_words = holder.is_some_and(|holder| holder.has_custom_prompt);
            (!own_words).then(|| Blank {
                area: placed.area(),
                kind: blank_name(kind),
            })
        };
        empty.filter_map(blank).collect()
    }

    pub fn frame(&self, text_box: TextBox) -> Option<Frame> {
        let placed = self.all.iter().find(|placed| placed.shape.id == text_box.shape)?;
        self.frame_of(placed, text_box.cell)
    }

    #[allow(clippy::arithmetic_side_effects)]
    pub fn hit(&self, at: (f64, f64)) -> Option<(TextBox, Place)> {
        let at = Point::new(at.0, at.1);
        let front_first = || self.all.iter().rev();
        let inside = front_first().find_map(|placed| {
            let text_box = placed.text_box_at(&self.ctx, at)?;
            self.frame_of(placed, text_box.cell)
        });
        let overflowing = || {
            let written = front_first().filter(|placed| placed.takes_words() && has_text(placed.shape));
            let mut frames = written.filter_map(|placed| self.frame_of(placed, None));
            frames.find(|frame| frame.layout.bounds().contains(frame.to_slide.inverse() * at))
        };
        let frame = inside.or_else(overflowing)?;
        Some((frame.text_box, frame.place_at((at.x, at.y))))
    }

    pub fn search(&self, mut ranges: impl FnMut(&Letters) -> Vec<Range<usize>>) -> Vec<Vec<Area>> {
        let mut found = Vec::new();
        for placed in &self.all {
            match &placed.shape.kind {
                ShapeKind::Table(table) => {
                    for (row, column, rect) in self.cells_with(table, &mut ranges) {
                        if let Some(cell) = table.cell(row, column) {
                            self.search_text(
                                placed,
                                &cell.text,
                                Some((row, column, rect)),
                                &mut ranges,
                                &mut found,
                            );
                        }
                    }
                }
                ShapeKind::Shape => {
                    if let Some(body) = &placed.shape.text {
                        self.search_text(placed, body, None, &mut ranges, &mut found);
                    }
                }
                _ => {}
            }
        }
        found
    }

    fn cells_with(
        &self,
        table: &Table,
        ranges: &mut impl FnMut(&Letters) -> Vec<Range<usize>>,
    ) -> Vec<(usize, usize, Rect)> {
        let mut has_hit = |cell: &TableCell| {
            stop::point();
            let mut paragraphs = cell.text.paragraphs.iter();
            paragraphs.any(|paragraph| !ranges(&self.letters(paragraph)).is_empty())
        };
        if !table.rows.iter().flat_map(|row| &row.cells).any(&mut has_hit) {
            return Vec::new();
        }
        cells(&self.ctx, table)
    }

    fn search_text(
        &self,
        placed: &Placed,
        body: &TextBody,
        cell: CellPlace,
        ranges: &mut impl FnMut(&Letters) -> Vec<Range<usize>>,
        found: &mut Vec<Vec<Area>>,
    ) {
        stop::point();
        let mut frame = None;
        for (number, paragraph) in body.paragraphs.iter().enumerate() {
            for hit in ranges(&self.letters(paragraph)) {
                stop::point();
                if frame.is_none() {
                    frame = self.frame_in(placed, cell);
                }
                let Some(frame) = &frame else {
                    return;
                };
                let areas = frame.areas((number, hit.start), (number, hit.end));
                if !areas.is_empty() {
                    found.push(areas);
                }
            }
        }
    }

    fn letters(&self, paragraph: &Paragraph) -> Letters {
        let mut letters = Letters::default();
        let mut start = 0_usize;
        for run in &paragraph.runs {
            let end = start.saturating_add(run.char_len());
            let drawn = match &run.kind {
                RunKind::Field { field } => self.fields.field_in(field, run.props.lang.as_deref()),
                _ => None,
            };
            if let Some(drawn) = drawn {
                drawn.chars().for_each(|letter| letters.push(letter, start..end));
            } else {
                for (at, letter) in (start..).zip(run.content().chars()) {
                    letters.push(letter, at..at.saturating_add(1));
                }
            }
            start = end;
        }
        letters
    }

    fn frame_of(&self, placed: &Placed, cell: Option<(usize, usize)>) -> Option<Frame> {
        let place = match (&placed.shape.kind, cell) {
            (ShapeKind::Table(table), Some(place)) => {
                let is_here = |(row, column, _): &(usize, usize, Rect)| (*row, *column) == place;
                Some(cells(&self.ctx, table).into_iter().find(is_here)?)
            }
            _ => None,
        };
        self.frame_in(placed, place)
    }

    fn frame_in(&self, placed: &Placed, cell: CellPlace) -> Option<Frame> {
        let (shape, rect, around, to_slide) = match (&placed.shape.kind, cell) {
            (ShapeKind::Table(table), Some((row, column, rect))) => {
                let body = table_cell_body(&self.ctx, table, row, column, table.cell(row, column)?);
                (Shape::table_cell(body), rect, rect, placed.to_slide)
            }
            (ShapeKind::Shape, None) => {
                let (width, height, to_slide) = placed.text_space();
                let rect = shape_geometry(placed.shape, width, height).text_rect;
                let around = Rect::new(0.0, 0.0, width, height);
                (placed.shape.clone(), rect, around, to_slide)
            }
            _ => return None,
        };
        let mut body = shape.text.clone().unwrap_or_default();
        if body.paragraphs.is_empty() {
            body.paragraphs.push(Paragraph::default());
        }
        let options = Opts {
            rect,
            fields: &self.fields,
            prompt_color: None,
            no_shrink: false,
        };
        let layout = layout(&self.ctx, &shape, &body, &options);
        Some(Frame {
            text_box: TextBox {
                shape: placed.shape.id,
                cell: cell.map(|(row, column, _)| (row, column)),
            },
            area: area_of(to_slide.transform_rect_bbox(around)),
            to_slide: text_transform(to_slide, rect, layout.rotation),
            fields: DrawnFields::of(&self.ctx, &shape, &body, &self.fields),
            shape,
            body,
            layout,
        })
    }
}

struct Above {
    to_slide: Affine,
    depth: usize,
    locked: bool,
}

#[allow(clippy::arithmetic_side_effects)]
fn place<'a>(ctx: &Ctx, shapes: &'a [Shape], above: &Above, all: &mut Vec<Placed<'a>>) {
    for shape in shapes.iter().filter(|shape| !shape.hidden) {
        let locked = above.locked || shape.locked || shape.diagram.is_some();
        let size = resolve::xfrm(ctx, shape);
        if !size.is_finite() {
            continue;
        }
        if let ShapeKind::Group { children, child } = &shape.kind {
            let space = Rect::new(child.x, child.y, child.x + child.w, child.y + child.h);
            if above.depth < DEEPEST_GROUP {
                let inside = Above {
                    to_slide: above.to_slide * group_child_affine(&size, space),
                    depth: above.depth.saturating_add(1),
                    locked,
                };
                place(ctx, children, &inside, all);
            }
            continue;
        }
        all.push(Placed {
            shape,
            to_slide: above.to_slide * size.affine(),
            width: size.w,
            height: size.h,
            grouped: above.depth > 0,
            locked,
        });
    }
}

fn has_text(shape: &Shape) -> bool {
    matches!(shape.kind, ShapeKind::Shape) && shape.text.as_ref().is_some_and(|text| !text.is_empty())
}

pub fn waits_for_words(shape: &Shape) -> bool {
    matches!(
        shape.ph_type(),
        Some(PhType::Title | PhType::CtrTitle | PhType::SubTitle | PhType::Body | PhType::Obj)
    )
}

fn holds_words(shape: &Shape) -> bool {
    let counted = matches!(shape.ph_type(), Some(PhType::SlideNum | PhType::Date));
    let takes_text = has_text(shape) || waits_for_words(shape) || shape.text_box;
    matches!(shape.kind, ShapeKind::Shape) && takes_text && !counted
}

impl Placed<'_> {
    fn takes_words(&self) -> bool {
        !self.locked && holds_words(self.shape)
    }

    fn area(&self) -> Area {
        area_of(
            self.to_slide
                .transform_rect_bbox(Rect::new(0.0, 0.0, self.width, self.height)),
        )
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn text_box_at(&self, ctx: &Ctx, at: Point) -> Option<TextBox> {
        let shape = self.shape.id;
        let at = self.to_slide.inverse() * at;
        if let ShapeKind::Table(table) = &self.shape.kind {
            let found = cells(ctx, table)
                .into_iter()
                .find(|(_, _, cell)| cell.contains(at));
            let cell = found.map(|(row, column, _)| (row, column))?;
            return (!self.locked).then_some(TextBox {
                shape,
                cell: Some(cell),
            });
        }
        let inside = Rect::new(0.0, 0.0, self.width, self.height).contains(at);
        (inside && self.takes_words()).then_some(TextBox { shape, cell: None })
    }

    fn text_space(&self) -> (f64, f64, Affine) {
        let [a, b, c, d, ..] = self.to_slide.as_coeffs();
        let (across, down) = (a.hypot(b), c.hypot(d));
        let usable = |scale: f64| scale.is_finite() && scale > 1e-9;
        if !self.grouped || !usable(across) || !usable(down) {
            return (self.width, self.height, self.to_slide);
        }
        let unscaled = self.to_slide.pre_scale_non_uniform(1.0 / across, 1.0 / down);
        (self.width * across, self.height * down, unscaled)
    }
}

fn cells(ctx: &Ctx, table: &Table) -> Vec<(usize, usize, Rect)> {
    table_cell_rects(table, &table_row_heights(ctx, table, &NoFields))
}

impl Frame {
    #[allow(clippy::arithmetic_side_effects)]
    pub fn place_at(&self, at: (f64, f64)) -> Place {
        let found = self.layout.hit(self.to_slide.inverse() * Point::new(at.0, at.1));
        self.fields.stored((found.para, found.ch))
    }

    #[allow(clippy::arithmetic_side_effects)]
    pub fn bar(&self, place: Place) -> Area {
        let (para, ch) = self.fields.drawn(place);
        let drawn = self.layout.caret_drawn(Pos { para, ch }, Affinity::Downstream);
        let Some((x, top, bottom)) = drawn else {
            return self.area;
        };
        let ends = [
            self.to_slide * Point::new(x, top),
            self.to_slide * Point::new(x, bottom),
        ];
        let bar = Rect::from_points(ends[0], ends[1]);
        let slanted = bar.width() > RIGHT_ANGLES && bar.height() > RIGHT_ANGLES;
        if slanted {
            return Area::new(bar.center().x, bar.y0, 0.0, bar.height());
        }
        area_of(bar)
    }

    pub fn areas(&self, from: Place, to: Place) -> Vec<Area> {
        let place = |place: Place| {
            let (para, ch) = self.fields.drawn(place);
            Pos { para, ch }
        };
        let on_slide = |rect: Rect| area_of(self.to_slide.transform_rect_bbox(rect));
        let areas = self.layout.selection_rects(place(from), place(to));
        areas.into_iter().map(on_slide).collect()
    }
}

fn area_of(rect: Rect) -> Area {
    Area::new(rect.x0, rect.y0, rect.width(), rect.height())
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;
    use deckcraft_engine::model::text::Run;
    use deckcraft_engine::model::{Diagram, Xfrm};
    use deckcraft_engine::Session;
    use serde_json::json;
    use std::sync::Arc;

    fn written(change: impl Fn(&mut Shape)) -> Presentation {
        let mut session = Session::new();
        let text_box = json!({"rect": [100, 100, 300, 60], "text": "Harbour"});
        let commands = [("file.new", json!({})), ("insert.textBox", text_box)];
        for (command, params) in commands {
            session.execute(command, &params).unwrap();
        }
        let mut deck = session
            .active()
            .map_or_default(|state| Presentation::clone(&state.doc));
        let slide = Arc::make_mut(&mut deck.slides[0]);
        let text_box = slide.shapes.split_off(slide.shapes.len() - 1);
        let space = Xfrm::new(0.0, 0.0, 960.0, 540.0);
        let mut group = Shape {
            id: ShapeId(900),
            xfrm: Some(space),
            kind: ShapeKind::Group {
                children: text_box,
                child: space,
            },
            ..Shape::default()
        };
        change(&mut group);
        slide.shapes = vec![group];
        deck
    }

    fn is_found(deck: &Presentation) -> bool {
        Stage::of(deck, 0).is_some_and(|stage| stage.hit((110.0, 120.0)).is_some())
    }

    #[test]
    fn text_of_a_locked_group_takes_no_finger() {
        assert!(is_found(&written(|_| {})));
        assert!(!is_found(&written(|group| group.locked = true)));
        assert!(!is_found(&written(|group| group.hidden = true)));
    }

    #[test]
    fn a_group_of_no_size_at_all_is_passed_over() {
        let deck = written(|group| {
            if let Some(space) = &mut group.xfrm {
                space.w = f64::NAN;
            }
        });
        assert!(!is_found(&deck));
    }

    #[test]
    fn the_caret_of_slanted_text_stands_upright_between_its_ends() {
        let deck = written(|group| {
            if let Some(space) = &mut group.xfrm {
                space.rot = 30.0;
            }
        });
        let stage = Stage::of(&deck, 0);
        let text_box = TextBox {
            shape: stage.as_ref().map_or(ShapeId(0), |stage| stage.all[0].shape.id),
            cell: None,
        };
        let frame = stage.and_then(|stage| stage.frame(text_box));
        let bar = frame.map_or_default(|frame| frame.bar((0, 3)));
        assert!(bar.width.abs() < 1e-9);
        assert!(bar.height > 5.0);
    }

    fn deck_with(command: &str, params: serde_json::Value) -> Presentation {
        let mut session = Session::new();
        for (command, params) in [("file.new", json!({})), (command, params)] {
            session.execute(command, &params).unwrap();
        }
        session
            .active()
            .map_or_default(|state| Presentation::clone(&state.doc))
    }

    fn last_shape(deck: &mut Presentation) -> &mut Shape {
        let slide = Arc::make_mut(&mut deck.slides[0]);
        let last = slide.shapes.len() - 1;
        &mut slide.shapes[last]
    }

    fn found(deck: &Presentation, word: &str) -> Vec<Vec<Area>> {
        let ranges = |letters: &Letters| {
            let start = letters.text().find(word);
            let found = start.and_then(|start| letters.origin(&(start..start + word.len())));
            found.into_iter().collect()
        };
        Stage::of(deck, 0).map_or_else(Vec::new, |stage| stage.search(ranges))
    }

    #[test]
    fn words_in_the_cells_of_a_table_are_found_in_their_cell() {
        let table = json!({"rows": 2, "cols": 2, "rect": [100, 100, 400, 100]});
        let mut deck = deck_with("insert.table", table);
        assert_eq!(found(&deck, "Boats"), Vec::<Vec<Area>>::new());
        if let ShapeKind::Table(table) = &mut last_shape(&mut deck).kind {
            table.rows[0].cells[1].text = TextBody::from_text("Boats");
            table.rows[1].cells[0].text = TextBody::from_text("Old Boats");
        }
        let corners: Vec<(bool, bool)> = found(&deck, "Boats")
            .iter()
            .map(|areas| (areas[0].x > 300.0, areas[0].y > 150.0))
            .collect();
        assert_eq!(corners, [(true, false), (false, true)]);
    }

    #[test]
    fn a_page_number_is_found_as_it_is_drawn() {
        let mut deck = written(|_| {});
        let mut field = Run::new("99");
        field.kind = RunKind::Field {
            field: "slidenum".to_owned(),
        };
        if let ShapeKind::Group { children, .. } = &mut last_shape(&mut deck).kind {
            if let Some(text) = &mut children[0].text {
                text.paragraphs[0].runs.insert(0, field);
            }
        }
        assert_eq!(found(&deck, "99Harbour"), Vec::<Vec<Area>>::new());
        let (all, number) = (found(&deck, "1Harbour"), found(&deck, "1"));
        assert_eq!((all.len(), number.len()), (1, 1));
        assert!((all[0][0].x - number[0][0].x).abs() < 0.01);
        assert!(all[0][0].width > 2.0 * number[0][0].width && number[0][0].width > 1.0);
    }

    #[test]
    fn locked_words_and_drawn_diagrams_are_found_and_hidden_ones_are_not() {
        assert_eq!(found(&written(|group| group.locked = true), "Harbour").len(), 1);
        assert_eq!(found(&written(|group| group.hidden = true), "Harbour").len(), 0);
        let diagram = written(|group| group.diagram = Some(Diagram::default()));
        assert_eq!(found(&diagram, "Harbour").len(), 1);
        assert!(!is_found(&diagram));
    }
}
