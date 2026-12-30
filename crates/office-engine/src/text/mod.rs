// SPDX-License-Identifier: LGPL-2.1-or-later
mod headings;
mod passage;
mod shift;
mod step;
mod target;
mod words;
mod writer;

pub use passage::Passage;
pub use step::{Align, Format, Look, Row, Spot, TextStep, Writing};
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
use wordcraft_engine::doc::{Block, Document, InlineObject, Paragraph, PartKind, Path, Pos, StoryRef};
use wordcraft_geom::Rect;
use wordcraft_layout::{DocLayout, Page, ParaLayout, Placed};
use wordcraft_render::{render_area_to, RenderOptions};

const REACH: f32 = 60.0;
const STYLES: usize = 60;
const BODY_LEVEL: u8 = 9;
const HEADING_CHARACTERS: usize = 80;

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    at: Pos,
    below: f64,
}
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
        let near = items_near(&self.document, page, part.y - REACH, part.y + part.h + REACH);
        let drawn = render_area_to(&self.document, &near, part, width, height, &options);
        Raster {
            width: drawn.width,
            height: drawn.height,
            rgba: drawn.pixels,
        }
    }

    pub fn words(&self, page: usize, from: (f64, f64), to: (f64, f64)) -> Option<Place> {
        let story = self.story_at(page, from);
        let (a, b) = (self.word(page, story, from)?, self.word(page, story, to)?);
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
        let name = self.heading_before(&hit.path).unwrap_or_default();
        if y <= 0.0 {
            return recent::Spot { name, ..start };
        }
        recent::Spot {
            y: y - f64::from(caret.top),
            letter: hit.off,
            name,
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

    pub fn mark(&self, page: usize, x: f64, y: f64) -> Option<Mark> {
        let at = self.hit(page, (x, y))?;
        let below = y - f64::from(self.layout.caret_on(&at, page)?.top);
        Some(Mark { at, below })
    }

    pub fn point(&self, mark: &Mark) -> Option<(f64, f64)> {
        let caret = self.layout.caret(&mark.at)?;
        Some((caret.x.into(), f64::from(caret.top) + mark.below))
    }

    fn word(&self, page: usize, story: StoryRef, at: (f64, f64)) -> Option<(Pos, Pos)> {
        word_around(&self.document, &self.hit_in(page, story, at)?)
    }

    fn story_at(&self, page: usize, at: (f64, f64)) -> StoryRef {
        self.layout
            .story_at(page, at.0 as f32, at.1 as f32)
            .unwrap_or_default()
    }

    fn hit(&self, page: usize, at: (f64, f64)) -> Option<Pos> {
        self.hit_in(page, self.story_at(page, at), at)
    }

    fn hit_in(&self, page: usize, story: StoryRef, at: (f64, f64)) -> Option<Pos> {
        self.layout.hit(page, at.0 as f32, at.1 as f32, story)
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

fn runs_down_the_page(document: &Document, story: StoryRef) -> bool {
    match story {
        StoryRef::Body => true,
        StoryRef::Part(id) => document
            .parts
            .get(&id)
            .is_some_and(|part| matches!(part.kind, PartKind::Footnote | PartKind::Endnote)),
    }
}

fn items_near(document: &Document, page: &Page, top: f32, bottom: f32) -> Page {
    let near = |from: f32, to: f32| to >= top && from <= bottom;
    let drawn = |item: &&Placed| match item {
        Placed::Lines {
            story,
            para,
            l0,
            l1,
            y,
            turn: TextDirection::Horizontal,
            ..
        } if runs_down_the_page(document, *story) => match (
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
    use wordcraft_engine::doc::props::Rgb;
    use wordcraft_engine::doc::Block;
    use wordcraft_engine::Session;
    use wordcraft_layout::display::{page_display, DisplayOptions, Draw};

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

    fn opened(name: &str) -> Session {
        let path = format!("{}/../../tests/documents/{name}", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(path).unwrap();
        shown(wordcraft_engine::io::open_bytes(name, &bytes).unwrap())
    }

    fn items_skipped_by_tiles_that_look_like_the_page(session: &mut Session) -> usize {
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
            skipped += page.items.len()
                - items_near(&session.doc, page, top - REACH, top + 100.0 + REACH)
                    .items
                    .len();
        }
        skipped
    }

    #[test]
    fn a_tile_drawn_from_nearby_items_looks_like_the_whole_page() {
        let mut session = letter();
        let skipped = items_skipped_by_tiles_that_look_like_the_page(&mut session);
        assert!(skipped > session.layout().pages[0].items.len());
        assert!(items_skipped_by_tiles_that_look_like_the_page(&mut opened("notes.docx")) > 0);
    }

    #[test]
    fn footnotes_then_endnotes_follow_the_text_and_can_be_marked() {
        let mut session = opened("notes.docx");
        let layout = session.layout();
        let page = &layout.pages[0];
        let view = TextView::new(session.doc.clone(), Arc::clone(&layout), None);
        let mut below = 0.0;
        let mut notes = Vec::new();
        for item in &page.items {
            let Placed::Lines { story, path, .. } = item else {
                continue;
            };
            let (top, bottom) = item.vertical_span();
            assert!(bottom < page.h, "{bottom} {}", page.h);
            if !matches!(story, StoryRef::Part(id) if session.doc.parts.contains_key(id)) {
                below = bottom.max(below);
                continue;
            }
            assert!(top >= below, "{top} {below}");
            below = bottom;
            let at = |off| Pos::new(*story, path.clone(), off);
            let paragraph = session.doc.para_at(&at(0)).unwrap();
            let caret = layout.caret(&at(paragraph.text.len() - 3)).unwrap();
            let point = (f64::from(caret.x), f64::from(caret.top + caret.height / 2.0));
            let word = view.words(0, point, point).unwrap().text;
            notes.push((paragraph.text.split(' ').nth(1).unwrap(), word));
        }
        let expected = [
            ("In", "nine"),
            ("Not", "Sundays"),
            ("The", "village"),
            ("The", "closed"),
            ("Its", "minute"),
        ];
        assert_eq!(notes, expected.map(|(first, last)| (first, last.to_owned())));
        let top = items_near(&session.doc, page, 0.0, 1.0);
        let is_note = |item: &Placed| matches!(item, Placed::Lines { story: StoryRef::Part(id), .. } if session.doc.parts.contains_key(id));
        assert!(!top.items.iter().any(is_note));
    }

    #[test]
    fn a_passage_taken_past_its_text_or_note_stays_in_it() {
        let mut session = opened("notes.docx");
        let layout = session.layout();
        let view = TextView::new(session.doc.clone(), Arc::clone(&layout), None);
        let mut texts: Vec<(StoryRef, String, (f64, f64))> = Vec::new();
        for item in &layout.pages[0].items {
            let Placed::Lines { story, path, .. } = item else {
                continue;
            };
            let at = Pos::new(*story, path.clone(), 0);
            let text = session.doc.para_at(&at).map_or("", |paragraph| &paragraph.text);
            if text.is_empty() {
                continue;
            }
            let first = text.find(char::is_alphanumeric).unwrap();
            let caret = layout.caret(&Pos { off: first, ..at }).unwrap();
            let start = (
                f64::from(caret.x) + 1.0,
                f64::from(caret.top + caret.height / 2.0),
            );
            texts.push((*story, text.replace(OBJ, ""), start));
        }
        let (_, first, top) = texts.first().unwrap();
        let (_, note, bottom) = texts.last().unwrap();
        let body: Vec<_> = texts
            .iter()
            .filter(|(story, ..)| *story == StoryRef::Body)
            .collect();
        let (_, end, _) = body.last().unwrap();
        let down = view.words(0, *top, *bottom).unwrap();
        assert!(
            !down.turned && down.text.starts_with(first.as_str()),
            "{}",
            down.text
        );
        let reached = down.text.lines().last().unwrap();
        assert!(!reached.is_empty() && end.starts_with(reached), "{reached}");
        let up = view.words(0, *bottom, *top).unwrap();
        assert!(!up.text.is_empty() && note.starts_with(&up.text), "{}", up.text);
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
    fn a_word_in_a_note_is_found_again_after_the_text_was_wrapped_anew() {
        let mut session = opened("notes.docx");
        let layout = session.layout();
        let wide = TextView::new(session.doc.clone(), Arc::clone(&layout), None);
        session.view.web_width = 200.0;
        let narrow = TextView::new(session.doc.clone(), session.layout(), None);
        let mut notes = 0;
        for item in &layout.pages[0].items {
            let Placed::Lines { story, path, .. } = item else {
                continue;
            };
            if !matches!(story, StoryRef::Part(id) if session.doc.parts.contains_key(id)) {
                continue;
            }
            let caret = layout.caret(&Pos::new(*story, path.clone(), 6)).unwrap();
            let (x, y) = (f64::from(caret.x), f64::from(caret.top + caret.height / 2.0));
            let spot = wide.mark(0, x, y).unwrap();
            assert_eq!(spot.at.story, *story);
            let there = narrow.point(&spot).unwrap();
            let words = wide.words(0, (x, y), (x, y)).unwrap().text;
            assert!(!words.is_empty());
            assert_eq!(narrow.words(0, there, there).unwrap().text, words);
            notes += 1;
        }
        assert_eq!(notes, 5);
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

    fn on_the_phone(name: &str) -> Session {
        let mut session = opened(name);
        session.view.web_width = 360.0;
        session
    }

    fn assert_all_in_sight(name: &str, objects: usize) -> Session {
        let mut session = on_the_phone(name);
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

    #[test]
    fn text_after_a_far_tab_and_behind_a_large_indent_stays_in_sight() {
        let mut session = assert_all_in_sight("margins.docx", 0);
        let layout = session.layout();
        let mut lines = Vec::new();
        for item in &layout.pages[0].items {
            let Placed::Lines { para, path, .. } = item else {
                continue;
            };
            let paragraph = session
                .doc
                .para_at(&Pos::new(StoryRef::Body, path.clone(), 0))
                .unwrap();
            lines.push(para.lines.len());
            if para.lines.len() == 1 {
                let end = Pos::new(StoryRef::Body, path.clone(), paragraph.text.len());
                assert!(layout.caret(&end).unwrap().x > 180.0, "{}", paragraph.text);
            }
        }
        assert_eq!(lines[..3], [1, 1, 1]);
        assert!(lines[3..].iter().all(|count| *count < 5), "{lines:?}");
    }

    #[test]
    fn rows_of_a_set_height_grow_to_their_text_and_empty_ones_stay_low() {
        let mut session = on_the_phone("rows.docx");
        let layout = session.layout();
        let mut heights = Vec::new();
        for item in &layout.pages[0].items {
            let Placed::Cell {
                rect,
                table,
                row,
                cell,
                ..
            } = item
            else {
                continue;
            };
            let mut path = table.0.clone();
            path.extend([*row as u32, *cell as u32]);
            for line in &layout.pages[0].items {
                if matches!(line, Placed::Lines { path: at, .. } if at.0.starts_with(&path)) && *row != 1 {
                    let (top, bottom) = line.vertical_span();
                    assert!(
                        top > rect.y - 0.01 && bottom < rect.bottom() + 0.01,
                        "row {row} cell {cell}"
                    );
                }
            }
            if *cell == 0 {
                heights.push(rect.h);
            }
        }
        assert!(heights[0] > 25.0 && heights[2] > 25.0, "{heights:?}");
        assert_eq!((heights[1], heights[3]), (3.0, 40.0));
    }

    #[test]
    fn text_without_a_colour_of_its_own_is_white_on_dark_ground() {
        let mut session = on_the_phone("shading.docx");
        let layout = session.layout();
        let drawn = page_display(&session.doc, &layout.pages[0], &DisplayOptions::default());
        let words: Vec<_> = drawn
            .iter()
            .filter_map(|draw| match draw {
                Draw::Glyphs { text, color, .. } => Some((text.as_str(), *color)),
                _ => None,
            })
            .collect();
        assert_eq!(
            words,
            [
                ("Dark paragraph", Rgb::WHITE),
                ("Dark cell", Rgb::WHITE),
                ("Pale cell inside", Rgb::BLACK),
                ("Below it", Rgb::WHITE),
                ("Bare cell", Rgb::BLACK),
                ("Pale paragraph", Rgb::BLACK),
                ("Green on dark", Rgb(0x92, 0xD0, 0x50)),
            ]
        );
    }

    #[test]
    fn big_first_letters_stand_together_beside_their_text() {
        let mut session = on_the_phone("initials.docx");
        let layout = session.layout();
        let mut letters = Vec::new();
        for item in &layout.pages[0].items {
            let Placed::Lines { para, l0: 0, x, .. } = item else {
                continue;
            };
            let line = &para.lines[0];
            let (count, ..) = para.drop_cap.unwrap();
            letters.push(count);
            let mut edge = 17.0;
            for (at, cluster) in para.clusters[..count].iter().enumerate() {
                let start = x + line.cl_left(at).unwrap();
                for glyph in &para.glyphs[cluster.g0 as usize..cluster.g1 as usize] {
                    assert!(start + glyph.dx > edge, "{count} {at}");
                    edge = start + glyph.dx + 5.0;
                }
            }
            assert!(x + line.cl_left(count).unwrap() > edge, "{count}");
            assert_eq!(line.height, para.lines[3].height);
        }
        assert_eq!(letters, [2, 3, 1]);
    }
}
