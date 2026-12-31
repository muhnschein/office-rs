// SPDX-License-Identifier: LGPL-2.1-or-later
use super::deck::deck_of;
use super::ink::Ink;
use deckcraft_engine::geom::{group_child_affine, Xfrm};
use deckcraft_engine::model::resolve::{self, Ctx};
use deckcraft_engine::model::style::PictureFill;
use deckcraft_engine::model::{Effects, Fill, Line, Presentation, Shape, ShapeId, ShapeKind};
use deckcraft_engine::render::{render_slide_part, shape_geometry, RenderOpts, ShapeState, SlidePart};
use gridcraft_engine::model::{Anchor, DrawnObject, Sheet};
use kurbo::{Affine, Rect, Shape as _};
use office_core::numbers::pixels;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const POINTS_PER_PIXEL: f64 = 0.75;
const WHOLE: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
const LINE_WIDTH: f64 = 0.75;
const LINE_REACH: f64 = 3.0;
const MOST_REACH: f64 = 2000.0;

pub struct Object {
    pub id: u32,
    pub reach: Rect,
    shapes: Vec<ShapeId>,
}

pub struct Drawing {
    deck: Presentation,
    texts: HashSet<ShapeId>,
    pub objects: Vec<Object>,
    pub replaced: HashSet<u32>,
}

impl Drawing {
    pub fn of(sheet: &Sheet, place: impl Fn(&Anchor) -> Rect) -> Option<Self> {
        let (kept, places) = kept_objects(sheet, place);
        if kept.is_empty() {
            return None;
        }
        let mut deck = deck_of(&kept, &sheet.drawn.theme)?;
        let shapes = std::mem::take(&mut Arc::make_mut(deck.slides.first_mut()?).shapes);
        if shapes.len() != kept.len() {
            return None;
        }
        let mut next = deck.next_id;
        let mut drawing = Self {
            deck,
            texts: HashSet::new(),
            objects: Vec::new(),
            replaced: HashSet::new(),
        };
        let mut slide = Vec::with_capacity(shapes.len());
        for ((mut shape, object), rect) in shapes.into_iter().zip(kept).zip(places) {
            if is_plain_picture(&shape) {
                continue;
            }
            if !object.group {
                drawing.replaced.insert(object.id);
            }
            shape.xfrm = Some(fitted(shape.xfrm.unwrap_or_default(), rect));
            let mut parts = Vec::new();
            part_text(shape, &mut next, &mut drawing.texts, &mut parts);
            drawing.objects.push(Object {
                id: object.id,
                reach: drawing.reach(&parts),
                shapes: parts.iter().map(|shape| shape.id).collect(),
            });
            slide.append(&mut parts);
        }
        Arc::make_mut(drawing.deck.slides.first_mut()?).shapes = slide;
        Some(drawing).filter(|drawing| !drawing.objects.is_empty())
    }

    fn reach(&self, shapes: &[Shape]) -> Rect {
        let looks = self
            .deck
            .slides
            .first()
            .and_then(|slide| Ctx::for_slide(&self.deck, slide));
        let reaches = looks.iter().flat_map(|looks| {
            shapes
                .iter()
                .filter_map(|shape| reach_of(looks, shape, Affine::IDENTITY))
        });
        let whole = reaches.reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
        Affine::scale(1.0 / POINTS_PER_PIXEL).transform_rect_bbox(whole)
    }

    pub fn paint(&self, ink: &mut Ink, shown: &[&Object]) {
        let Some(reach) = shown.iter().map(|object| object.reach).reduce(|a, b| a.union(b)) else {
            return;
        };
        let shown: HashSet<ShapeId> = shown.iter().flat_map(|object| &object.shapes).copied().collect();
        let all = self.objects.iter().flat_map(|object| &object.shapes);
        let skip: Vec<ShapeId> = all.filter(|id| !shown.contains(id)).copied().collect();
        let state = |id: ShapeId| ShapeState {
            clip: self.texts.contains(&id).then_some(WHOLE),
            ..ShapeState::default()
        };
        let [zoom, _, _, _, x, y] = ink.view.as_coeffs();
        let place = ink.view.transform_rect_bbox(reach);
        ink.layer(place, |place| {
            let options = RenderOpts {
                scale: zoom / POINTS_PER_PIXEL,
                offset: (x - place.x0, y - place.y0),
                size: Some((pixels(place.width()), pixels(place.height()))),
                skip: &skip,
                state: Some(&state),
                ..RenderOpts::default()
            };
            render_slide_part(&self.deck, 0, SlidePart::Content, &options).pixels
        });
    }
}

fn kept_objects(sheet: &Sheet, place: impl Fn(&Anchor) -> Rect) -> (Vec<&DrawnObject>, Vec<Rect>) {
    let images = sheet.images.iter().map(|image| (image.id, &image.anchor));
    let shapes = sheet.shapes.iter().map(|shape| (shape.id, &shape.anchor));
    let anchors: HashMap<u32, &Anchor> = images.chain(shapes).collect();
    let placed = |object: &DrawnObject| {
        let rect = if object.group {
            place(&object.anchor)
        } else {
            place(anchors.get(&object.id)?)
        };
        rect.is_finite().then_some(rect)
    };
    let objects = sheet.drawn.objects.iter();
    objects
        .filter_map(|object| Some((object, placed(object)?)))
        .unzip()
}

fn is_plain_picture(shape: &Shape) -> bool {
    let ShapeKind::Picture { fill } = &shape.kind else {
        return false;
    };
    let whole = PictureFill {
        media: fill.media,
        svg: fill.svg,
        ..PictureFill::default()
    };
    let upright = shape
        .xfrm
        .is_none_or(|own| own.rot == 0.0 && !own.flip_h && !own.flip_v);
    let line = shape.line.as_ref().and_then(|line| line.fill.as_ref());
    upright
        && *fill == whole
        && shape.geom.preset_name() == Some("rect")
        && shape.fill.as_ref().is_none_or(Fill::is_none)
        && line.is_none_or(Fill::is_none)
        && shape.effects.is_none()
        && shape.style.is_none()
        && !shape.hidden
}

fn fitted(own: Xfrm, rect: Rect) -> Xfrm {
    let half_turn = own.rot.rem_euclid(180.0);
    let (width, height) = if (45.0..135.0).contains(&half_turn) {
        (rect.height(), rect.width())
    } else {
        (rect.width(), rect.height())
    };
    Xfrm {
        x: (rect.center().x - width / 2.0) * POINTS_PER_PIXEL,
        y: (rect.center().y - height / 2.0) * POINTS_PER_PIXEL,
        w: width * POINTS_PER_PIXEL,
        h: height * POINTS_PER_PIXEL,
        ..own
    }
}

fn part_text(mut shape: Shape, next: &mut u32, texts: &mut HashSet<ShapeId>, out: &mut Vec<Shape>) {
    if let ShapeKind::Group { children, .. } = &mut shape.kind {
        for child in std::mem::take(children) {
            part_text(child, next, texts, children);
        }
    }
    let text = shape.text.take().filter(|text| !text.is_empty());
    let words = text.map(|text| {
        *next = next.saturating_add(1);
        texts.insert(ShapeId(*next));
        let mut style = shape.style.clone();
        if let Some(style) = &mut style {
            style.effect_ref.0 = 0;
        }
        Shape {
            id: ShapeId(*next),
            xfrm: shape.xfrm,
            geom: shape.geom.clone(),
            fill: Some(Fill::None),
            line: Some(Line::none()),
            effects: Some(Effects::default()),
            text_box: shape.text_box,
            hidden: shape.hidden,
            text: Some(text),
            style,
            ..Shape::default()
        }
    });
    out.push(shape);
    out.extend(words);
}

#[allow(clippy::arithmetic_side_effects)]
fn reach_of(looks: &Ctx, shape: &Shape, outer: Affine) -> Option<Rect> {
    let own = shape.xfrm?;
    let rect = if let ShapeKind::Group { children, child } = &shape.kind {
        let inner = outer * group_child_affine(&own, child.rect());
        children
            .iter()
            .filter_map(|child| reach_of(looks, child, inner))
            .reduce(|a, b| a.union(b))?
    } else {
        let outline = shape_geometry(shape, own.w, own.h).outline().bounding_box();
        let whole = outline.union(Rect::new(0.0, 0.0, own.w, own.h));
        (outer * own.affine()).transform_rect_bbox(whole)
    };
    let line = resolve::line(looks, shape).0.width.unwrap_or(LINE_WIDTH);
    let effects = resolve::effects(looks, shape).0.unwrap_or_default();
    let spill = (line * LINE_REACH + 1.0).max(effects_reach(&effects, own.w.max(own.h)));
    let spill = if spill.is_finite() { spill } else { MOST_REACH };
    let spill = spill.clamp(0.0, MOST_REACH);
    Some(rect.inflate(spill, spill)).filter(Rect::is_finite)
}

fn effects_reach(effects: &Effects, side: f64) -> f64 {
    let shadow = effects.outer_shadow.as_ref().map_or(0.0, |shadow| {
        let slant = (shadow.kx.abs() + shadow.ky.abs()).min(90.0) / 45.0;
        shadow.dist + shadow.blur + (shadow.sx.max(shadow.sy) - 1.0 + slant).max(0.0) * side
    });
    let glow = effects.glow.as_ref().map_or(0.0, |glow| glow.radius);
    let mirrored = effects
        .reflection
        .as_ref()
        .map_or(0.0, |mirrored| side + mirrored.dist);
    let deep = effects.raw3d.as_ref().map_or(0.0, |_| side);
    shadow.max(glow).max(mirrored).max(deep)
}
