// SPDX-License-Identifier: LGPL-2.1-or-later
mod passage;
mod shift;
mod step;
mod writer;

pub use passage::Passage;
pub use step::{Align, Format, Look, Spot, TextStep, Writing};
pub use writer::Writer;

use crate::raster::Raster;
use crate::view::Place;
use office_core::tiles::Area;
use std::sync::Arc;
use wordcraft_engine::doc::para::OBJ;
use wordcraft_engine::doc::props::TextDirection;
use wordcraft_engine::doc::styles::{Style, StyleKind};
use wordcraft_engine::doc::{Document, InlineObject, Pos, StoryRef};
use wordcraft_geom::Rect;
use wordcraft_layout::{DocLayout, Page, ParaLayout, Placed};
use wordcraft_render::{render_area_to, RenderOptions};

const REACH: f32 = 60.0;
const STYLES: usize = 60;

pub struct TextView {
    document: Arc<Document>,
    layout: Arc<DocLayout>,
}

impl TextView {
    pub fn new(document: Document, layout: Arc<DocLayout>) -> TextView {
        TextView {
            document: Arc::new(document),
            layout,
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
        let start = if a.0 <= b.0 { a.0 } else { b.0 };
        let end = if a.1 >= b.1 { a.1 } else { b.1 };
        let areas = self.areas(page, &start, &end);
        (!areas.is_empty()).then(|| Place {
            text: self.text_between(&start, &end),
            areas,
            ..Place::default()
        })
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
        let sheet = &self.document.styles;
        let of_paragraphs = |style: &&Style| style.kind == StyleKind::Paragraph && !style.hidden;
        let mut styles: Vec<&Style> = sheet.gallery().into_iter().filter(of_paragraphs).collect();
        if styles.is_empty() {
            styles = sheet.styles.iter().filter(of_paragraphs).collect();
        }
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
    use wordcraft_engine::Session;

    #[test]
    fn a_tile_drawn_from_nearby_items_looks_like_the_whole_page() {
        let bytes = include_bytes!("../../../../tests/documents/letter.docx");
        let mut session = Session::new(wordcraft_engine::io::open_bytes("letter.docx", bytes).unwrap());
        session.view.mode = wordcraft_layout::ViewMode::Web;
        session.view.web_width = 400.0;
        let layout = session.layout();
        let view = TextView::new(session.doc.clone(), Arc::clone(&layout));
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
}
