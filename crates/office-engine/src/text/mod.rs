// SPDX-License-Identifier: LGPL-2.1-or-later
mod headings;
mod passage;
mod search;
mod shift;
mod step;
mod target;
mod words;
mod writer;

pub use passage::Passage;
pub use shift::moved_in_text;
pub use step::{Align, Format, Look, Row, Spot, TextSpot, TextStep, Writing};
pub use target::{Piece, Target, Title};
pub use writer::Writer;

use crate::pictures::Pictures;
use crate::raster::Raster;
use crate::text::headings::Heading;
use crate::view::Place;
use office_core::recent;
use office_core::tiles::Area;
use std::sync::{Arc, OnceLock};
use wordcraft_engine::doc::para::OBJ;
use wordcraft_engine::doc::props::TextDirection;
use wordcraft_engine::doc::styles::{Style, StyleKind};
use wordcraft_engine::doc::{Block, Document, InlineObject, Paragraph, Path, Pos, StoryRef};
use wordcraft_geom::Rect;
use wordcraft_layout::{DocLayout, Page, ParaLayout, Placed};
use wordcraft_render::{render_area_to, RenderOptions};

const REACH: f32 = 60.0;
const STYLES: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    at: Pos,
    below: f64,
}
const BODY_LEVEL: u8 = 9;
const HEADING_CHARACTERS: usize = 80;

impl Mark {
    fn exactly(at: Pos) -> Mark {
        Mark { at, below: 0.0 }
    }
}

pub struct TextView {
    document: Arc<Document>,
    layout: Arc<DocLayout>,
    headings: OnceLock<Vec<Heading>>,
    _pictures: Option<Arc<Pictures>>,
}

impl TextView {
    pub fn new(document: Document, layout: Arc<DocLayout>, pictures: Option<Arc<Pictures>>) -> TextView {
        TextView {
            document: Arc::new(document),
            layout,
            headings: OnceLock::new(),
            _pictures: pictures,
        }
    }

    pub fn page_count(&self) -> usize {
        self.layout.pages.len()
    }

    pub fn page_size(&self, page: usize) -> (f64, f64) {
        self.layout
            .pages
            .get(page)
            .map_or((0.0, 0.0), |page| (page.w.into(), page.h.into()))
    }

    pub fn paint(&self, page: usize, zoom: f64, area: &Area) -> Raster {
        let Some(page) = self.layout.pages.get(page) else {
            return Raster::default();
        };
        let part = Rect {
            x: (area.x / zoom) as f32,
            y: (area.y / zoom) as f32,
            w: (area.width / zoom) as f32,
            h: (area.height / zoom) as f32,
        };
        let options = RenderOptions {
            baseline_snap: true,
            ..RenderOptions::default()
        };
        let (width, height) = (area.width as u32, area.height as u32);
        let near = items_near(page, part.y - REACH, part.y + part.h + REACH);
        let drawn = render_area_to(&self.document, &near, part, width, height, &options);
        Raster {
            width: drawn.width,
            height: drawn.height,
            rgba: drawn.pixels,
        }
    }

    pub fn words(&self, page: usize, from: (f64, f64), to: (f64, f64)) -> Option<Place> {
        let (a, b) = (self.word(page, from)?, self.word(page, to)?);
        let turned = a.0 > b.0;
        let start = if a.0 <= b.0 { a.0 } else { b.0 };
        let end = if a.1 >= b.1 { a.1 } else { b.1 };
        let areas = self.areas(page, &start, &end);
        (!areas.is_empty()).then(|| Place {
            text: self.text_between(&start, &end),
            areas,
            turned,
            ..Place::default()
        })
    }

    pub fn mark(&self, page: usize, x: f64, y: f64) -> Option<Mark> {
        let at = self.hit(page, (x, y))?;
        let below = y - f64::from(self.layout.caret_on(&at, page)?.top);
        Some(Mark { at, below })
    }

    pub fn point(&self, mark: &Mark) -> Option<(f64, f64)> {
        let caret = self.layout.caret(&mark.at)?;
        Some((caret.x.into(), f64::from(caret.top) + mark.below))
    }

    pub fn reading(&self, page: usize, y: f64) -> recent::Spot {
        let start = recent::Spot {
            page,
            y,
            ..recent::Spot::default()
        };
        let middle = self.page_size(page).0 / 2.0;
        let Some(hit) = self.layout.hit(page, middle as f32, y as f32, StoryRef::Body) else {
            return start;
        };
        let Some(caret) = self.layout.caret(&hit) else {
            return start;
        };
        recent::Spot {
            y: y - f64::from(caret.top),
            letter: hit.off,
            name: self.heading_before(&hit.path).unwrap_or_default(),
            paragraph: hit.path.0,
            ..start
        }
    }

    pub fn find(&self, spot: &recent::Spot) -> f64 {
        if spot.paragraph.is_empty() {
            return spot.y;
        }
        let at = Pos::new(StoryRef::Body, Path(spot.paragraph.clone()), spot.letter);
        self.layout.caret(&at).map_or_else(
            || self.last_line_before(&at.path),
            |line| f64::from(line.top) + spot.y,
        )
    }

    fn last_line_before(&self, path: &Path) -> f64 {
        let paths = self.document.para_paths(StoryRef::Body);
        let before = paths.iter().rev().filter(|other| *other <= path);
        let line = |path: &Path| self.layout.caret(&Pos::new(StoryRef::Body, path.clone(), 0));
        before
            .map(line)
            .find_map(|line| line)
            .map_or(0.0, |line| line.top.into())
    }

    fn heading_before(&self, path: &Path) -> Option<String> {
        let last = usize::try_from(*path.0.first()?).ok()?;
        let blocks = self.document.body.get(..=last)?;
        blocks.iter().rev().find_map(|block| match &**block {
            Block::Para(paragraph) => self.heading(paragraph),
            Block::Table(_) => None,
        })
    }

    fn heading(&self, paragraph: &Paragraph) -> Option<String> {
        let props = &paragraph.props;
        if props.outline_level.is_none() && props.style.is_none() {
            return None;
        }
        let level = self.document.styles.resolve_para(props).outline_level?;
        let text: String = paragraph
            .plain_text()
            .trim()
            .chars()
            .take(HEADING_CHARACTERS)
            .collect();
        (level < BODY_LEVEL && !text.is_empty()).then_some(text)
    }

    fn word(&self, page: usize, at: (f64, f64)) -> Option<(Pos, Pos)> {
        word_around(&self.document, &self.hit(page, at)?)
    }

    fn hit(&self, page: usize, at: (f64, f64)) -> Option<Pos> {
        let (x, y) = (at.0 as f32, at.1 as f32);
        let story = self.layout.story_at(page, x, y).unwrap_or_default();
        self.layout.hit(page, x, y, story)
    }

    fn areas(&self, page: usize, start: &Pos, end: &Pos) -> Vec<Area> {
        let rects = self.layout.selection_rects(&self.document, start, end, page);
        let here = rects.iter().filter(|(on, _)| *on == page);
        here.map(|(_, r)| Area::new(r.x.into(), r.y.into(), r.w.into(), r.h.into()))
            .collect()
    }

    fn bar(&self, at: &Pos) -> Area {
        self.layout.caret(at).map_or_else(Area::default, |bar| {
            Area::new(bar.x.into(), bar.top.into(), bar.width.into(), bar.height.into())
        })
    }

    pub fn styles(&self) -> Vec<(String, String)> {
        let mut styles = self.document.styles.gallery();
        styles.retain(|style| style.kind == StyleKind::Paragraph);
        styles.sort_by_key(|style| style.id != "Normal");
        let named = |style: &Style| (style.id.clone(), style.name.clone());
        styles.into_iter().take(STYLES).map(named).collect()
    }

    fn text_between(&self, start: &Pos, end: &Pos) -> String {
        let mut text = String::new();
        for path in self.document.paths_between(start, end) {
            let at = Pos::new(start.story, path.clone(), 0);
            let Some(paragraph) = self.document.para_at(&at) else {
                continue;
            };
            let from = if path == start.path { start.off } else { 0 };
            let to = if path == end.path {
                end.off
            } else {
                paragraph.text.len()
            };
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(paragraph.text.get(from..to).unwrap_or_default());
        }
        text.retain(|c| c != OBJ);
        text
    }
}

fn word_around(document: &Document, at: &Pos) -> Option<(Pos, Pos)> {
    let paragraph = document.para_at(at)?;
    let is_unseen = |object: &InlineObject| object.is_marker() || object.is_floating();
    let mut from = at.off;
    while paragraph.object_at(from).is_some_and(is_unseen) {
        from += OBJ.len_utf8();
    }
    let (start, end) = paragraph.word_at(from);
    let word = paragraph.text.get(start..end)?.trim_end();
    let end = if word.is_empty() { end } else { start + word.len() };
    let edge = |off: usize| Pos::new(at.story, at.path.clone(), off);
    Some((edge(start), edge(end)))
}

fn most(sizes: impl Iterator<Item = f32>) -> f32 {
    sizes.fold(0.0, f32::max)
}

fn overhang(paragraph: &ParaLayout) -> f32 {
    let largest = most(paragraph.styles.iter().map(|style| style.size));
    let raised = most(paragraph.styles.iter().map(|style| style.shift.abs()));
    let pictures = most(paragraph.clusters.iter().map(|c| c.obj_h.abs() + c.obj_d.abs()));
    raised + pictures + 2.0 * largest
}

fn items_near(page: &Page, top: f32, bottom: f32) -> Page {
    let near = |from: f32, to: f32| to >= top && from <= bottom;
    let drawn = |item: &&Placed| match item {
        Placed::Lines {
            story: StoryRef::Body,
            para,
            l0,
            l1,
            y,
            turn: TextDirection::Horizontal,
            ..
        } => match (
            para.lines.get(*l0),
            para.lines.get(*l0..*l1).and_then(<[_]>::last),
        ) {
            (Some(first), Some(last)) => {
                let over = overhang(para);
                near(y - over, y + last.top + last.height - first.top + over)
            }
            _ => true,
        },
        Placed::Fill { rect, .. } => near(rect.y, rect.y + rect.h),
        Placed::Rule { y0, y1, .. } => near(y0.min(*y1), y0.max(*y1)),
        _ => true,
    };
    Page {
        w: page.w,
        h: page.h,
        section: page.section,
        number: page.number,
        items: page.items.iter().filter(drawn).cloned().collect(),
        body: page.body,
        first_block: page.first_block,
        markup: page.markup,
        sect_frames: page.sect_frames.clone(),
        ..Page::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordcraft_engine::doc::Block;
    use wordcraft_engine::Session;

    fn letter() -> Session {
        let bytes = include_bytes!("../../../../tests/documents/letter.docx");
        shown(wordcraft_engine::io::open_bytes("letter.docx", bytes).unwrap())
    }

    fn shown(document: Document) -> Session {
        let mut session = Session::new(document);
        session.view.mode = wordcraft_layout::ViewMode::Web;
        session.view.web_width = 400.0;
        session
    }

    #[test]
    fn a_tile_drawn_from_nearby_items_looks_like_the_whole_page() {
        let mut session = letter();
        let layout = session.layout();
        let view = TextView::new(session.doc.clone(), Arc::clone(&layout), None);
        let page = &layout.pages[0];
        let options = RenderOptions {
            baseline_snap: true,
            ..RenderOptions::default()
        };
        let mut skipped = 0;
        for row in 0..(page.h / 100.0) as usize {
            let top = row as f32 * 100.0;
            let part = Rect {
                x: 0.0,
                y: top,
                w: 400.0,
                h: 100.0,
            };
            let whole = render_area_to(&session.doc, page, part, 800, 200, &options);
            let tile = view.paint(0, 2.0, &Area::new(0.0, f64::from(top) * 2.0, 800.0, 200.0));
            assert!(tile.rgba == whole.pixels, "tile at {top}");
            skipped += page.items.len() - items_near(page, top - REACH, top + 100.0 + REACH).items.len();
        }
        assert!(skipped > page.items.len());
    }

    #[test]
    fn a_word_is_found_again_after_the_text_was_wrapped_anew() {
        let mut session = letter();
        let layout = session.layout();
        let wide = TextView::new(session.doc.clone(), layout, None);
        session.view.web_width = 200.0;
        let layout = session.layout();
        let narrow = TextView::new(session.doc.clone(), layout, None);
        let mut moved = 0;
        for y in (40..wide.page_size(0).1 as u32).step_by(90).map(f64::from) {
            let Some(word) = wide.words(0, (120.0, y), (120.0, y)) else {
                continue;
            };
            if word.text.is_empty() || word.text.contains(OBJ) {
                continue;
            }
            let line = word.areas[0];
            let (x, y) = (line.x + line.width / 2.0, line.y + line.height / 2.0);
            let mark = wide.mark(0, x, y).unwrap();
            let same = wide.point(&mark).unwrap();
            assert!(
                (same.1 - y).abs() < 0.01 && (same.0 - x).abs() < line.width,
                "{same:?} {x} {y}"
            );
            let there = narrow.point(&mark).unwrap();
            assert_eq!(narrow.words(0, there, there).unwrap().text, word.text);
            moved += usize::from((there.1 - y).abs() > 50.0);
        }
        assert!(moved > 5, "{moved}");
        assert_eq!(wide.mark(1, 40.0, 40.0), None);
    }

    #[test]
    fn a_first_letter_word_has_enlarged_keeps_its_size() {
        let mut session = letter();
        let layout = session.layout();
        let first = |item: &Placed| match item {
            Placed::Lines { para, l0: 0, .. } if para.drop_cap.is_some() => {
                let style = &para.styles[para.clusters[0].style as usize];
                Some((style.size, style.shift))
            }
            _ => None,
        };
        let letters: Vec<_> = layout.pages[0].items.iter().filter_map(first).collect();
        assert_eq!(letters, [(110.0, 0.0), (110.0, 0.0)]);
    }

    #[test]
    fn a_short_paragraph_after_a_big_first_letter_ends_there() {
        let session = letter();
        let texts: Vec<&str> = session
            .doc
            .body
            .iter()
            .filter_map(|block| match &**block {
                Block::Para(paragraph) => Some(paragraph.text.as_str()),
                _ => None,
            })
            .collect();
        let at = texts.iter().position(|text| *text == "Short.").unwrap();
        assert!(texts[at + 1].starts_with("Note 1."));
    }

    #[test]
    fn letters_of_hundreds_of_points_run_on_into_the_next_tile() {
        let mut document = Document::from_text("Wj");
        for block in &mut document.body {
            if let Block::Para(paragraph) = Arc::make_mut(block) {
                paragraph.runs[0].props.size = Some(250.0);
            }
        }
        let mut session = shown(document);
        let layout = session.layout();
        let view = TextView::new(session.doc.clone(), Arc::clone(&layout), None);
        let height = (2.0 * view.page_size(0).1).floor();
        let whole = view.paint(0, 2.0, &Area::new(0.0, 0.0, 800.0, height));
        for (column, row) in (0..16).flat_map(|c| (0..height as u32 / 50).map(move |r| (c * 50, r * 50))) {
            let tile = view.paint(0, 2.0, &Area::new(column.into(), row.into(), 50.0, 50.0));
            for (x, y) in (0..50).flat_map(|x| (0..50).map(move |y| (x, y))) {
                let (here, there) = (
                    tile.pixel(x, y).unwrap(),
                    whole.pixel(column + x, row + y).unwrap(),
                );
                assert!(
                    here[0].abs_diff(there[0]) < 8,
                    "{column} {row}: {here:?} {there:?}"
                );
            }
        }
        assert!(whole.rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[0] == 0));
    }

    fn assert_all_in_sight(name: &str, objects: usize) -> Session {
        let path = format!("{}/../../tests/documents/{name}", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(path).unwrap();
        let mut session = shown(wordcraft_engine::io::open_bytes(name, &bytes).unwrap());
        session.view.web_width = 360.0;
        let layout = session.layout();
        let page = &layout.pages[0];
        let inside = |x0: f32, x1: f32| x0 >= 17.0 && x1 <= 343.0;
        let mut placed: Vec<Rect> = Vec::new();
        for item in &page.items {
            match item {
                Placed::Object { rect, spin, .. } => {
                    let bounds = spin.bounds(*rect);
                    assert!(inside(bounds.x, bounds.right()), "{bounds:?}");
                    assert!(bounds.bottom() <= page.h, "{bounds:?}");
                    let inner = shrunk(bounds, 0.1);
                    assert!(!placed.iter().any(|other| other.intersects(&inner)), "{bounds:?}");
                    placed.push(bounds);
                }
                Placed::Rule { x0, x1, .. } => assert!(inside(*x0, *x1), "{x0} {x1}"),
                _ => {}
            }
        }
        assert_eq!(placed.len(), objects);
        for item in &page.items {
            let Placed::Lines {
                story: StoryRef::Body,
                path,
                ..
            } = item
            else {
                continue;
            };
            let edge = |off| Pos::new(StoryRef::Body, path.clone(), off);
            let paragraph = session.doc.para_at(&edge(0)).unwrap();
            let text = paragraph.text.trim_end_matches(wordcraft_engine::doc::para::OBJ);
            for (_, line) in layout.selection_rects(&session.doc, &edge(0), &edge(text.len()), 0) {
                assert!(inside(line.x, line.right()), "{text} {line:?}");
                let inner = shrunk(line, 4.0);
                let over = placed.iter().find(|object| object.intersects(&inner));
                assert_eq!(over, None, "{text} {line:?}");
            }
        }
        session
    }

    fn shrunk(rect: Rect, by: f32) -> Rect {
        Rect::new(rect.x + by, rect.y + by, rect.w - 2.0 * by, rect.h - 2.0 * by)
    }

    #[test]
    fn wide_and_floating_pictures_fit_the_page_and_hide_nothing() {
        assert_all_in_sight("pictures.docx", 7);
    }

    #[test]
    fn boxes_turned_pictures_and_pictures_in_cells_hide_nothing_either() {
        let mut session = assert_all_in_sight("objects.docx", 9);
        let layout = session.layout();
        let boxes: Vec<_> = layout.pages[0]
            .items
            .iter()
            .filter_map(|item| match item {
                Placed::Lines {
                    story: StoryRef::Part(_),
                    para,
                    l1,
                    ..
                } => Some((*l1, para.lines.len())),
                _ => None,
            })
            .collect();
        assert_eq!(boxes.len(), 2);
        assert!(boxes.iter().all(|(shown, lines)| shown == lines), "{boxes:?}");
    }
}
