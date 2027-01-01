// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::pictures::Pictures;
use crate::raster::Raster;
use craft_math::{math, omml};
use deckcraft_engine::model::text::{Paragraph, Run, RunKind};
use deckcraft_engine::model::{Presentation, ShapeId, Slide};
use deckcraft_engine::render::{render_slide, RenderOpts};
use office_core::numbers::pixels;
use office_core::tiles::Area;
use std::sync::Arc;

const MOST_NOTES: usize = 20_000;
const RIGHT_TO_LEFT: &str = "\u{200f}";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edited {
    pub page: usize,
    pub shape: Option<ShapeId>,
}

#[derive(Clone)]
struct Drawn {
    slide: Arc<Slide>,
    name: Arc<str>,
    edited: Option<Edited>,
    revision: u64,
}

pub struct SlidesView {
    slides: Arc<Presentation>,
    edited: Option<Edited>,
    drawn: Vec<Drawn>,
    _pictures: Option<Arc<Pictures>>,
}

impl SlidesView {
    pub fn new(
        slides: Arc<Presentation>,
        edited: Option<Edited>,
        revision: u64,
        before: Option<&Self>,
        pictures: Option<Arc<Pictures>>,
    ) -> Self {
        let draw = |(page, slide): (usize, &Arc<Slide>)| {
            let edited = edited.filter(|edited| edited.page == page);
            let known = before.and_then(|before| before.drawn.get(page));
            let known = known.filter(|drawn| Arc::ptr_eq(&drawn.slide, slide) && drawn.edited == edited);
            known.cloned().unwrap_or_else(|| Drawn {
                slide: Arc::clone(slide),
                name: name_of(slide).into(),
                edited,
                revision,
            })
        };
        Self {
            drawn: slides.slides.iter().enumerate().map(draw).collect(),
            slides,
            edited,
            _pictures: pictures,
        }
    }

    pub fn slides(&self) -> &Arc<Presentation> {
        &self.slides
    }

    pub fn page_revision(&self, page: usize) -> u64 {
        self.drawn.get(page).map_or(0, |drawn| drawn.revision)
    }

    pub fn page_name(&self, page: usize) -> &str {
        self.drawn.get(page).map_or("", |drawn| &drawn.name)
    }

    pub fn is_hidden(&self, page: usize) -> bool {
        self.slides.slides.get(page).is_some_and(|slide| slide.hidden)
    }

    pub fn page_count(&self) -> usize {
        self.slides.slides.len()
    }

    pub fn page_size(&self) -> (f64, f64) {
        (self.slides.slide_size.width, self.slides.slide_size.height)
    }

    pub fn has_notes(&self, page: usize) -> bool {
        self.paragraphs(page).iter().any(is_written)
    }

    pub fn notes(&self, page: usize) -> Vec<String> {
        let mut left = MOST_NOTES;
        let mut notes = Vec::new();
        for paragraph in self
            .paragraphs(page)
            .iter()
            .filter(|paragraph| is_written(paragraph))
        {
            if left == 0 {
                break;
            }
            let text: String = paragraph.runs.iter().flat_map(shown).take(left).collect();
            left = left.saturating_sub(text.chars().count());
            let mark = if paragraph.props.rtl == Some(true) {
                RIGHT_TO_LEFT
            } else {
                ""
            };
            notes.push(format!("{mark}{text}"));
        }
        notes
    }

    fn paragraphs(&self, page: usize) -> &[Paragraph] {
        self.slides
            .slides
            .get(page)
            .map_or(&[], |slide| &slide.notes.paragraphs)
    }

    pub fn show_from(&self, page: usize) -> Vec<usize> {
        let slides = self.slides.slides.iter().enumerate();
        slides
            .filter(|(index, slide)| *index == page || !slide.hidden)
            .map(|(index, _)| index)
            .collect()
    }

    pub fn paint(&self, page: usize, zoom: f64, area: &Area) -> Raster {
        let edited = self.edited.filter(|edited| edited.page == page);
        let options = RenderOpts {
            edit: edited.is_some(),
            editing_text: edited.and_then(|edited| edited.shape),
            prompt: Some(&|_| String::new()),
            scale: zoom,
            offset: (-area.x, -area.y),
            size: Some((pixels(area.width), pixels(area.height))),
            ..RenderOpts::default()
        };
        let drawn = render_slide(&self.slides, page, &options);
        Raster {
            width: drawn.width,
            height: drawn.height,
            rgba: drawn.pixels,
        }
    }
}

fn name_of(slide: &Slide) -> String {
    let title = one_line(&slide.title());
    if !title.is_empty() {
        return title;
    }
    let texts = slide.shapes.iter().filter_map(|shape| shape.text.as_ref());
    let first = texts
        .flat_map(|text| &text.paragraphs)
        .find(|words| is_written(words));
    first.map_or_else(String::new, |words| {
        one_line(&words.runs.iter().flat_map(shown).collect::<String>())
    })
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_written(paragraph: &Paragraph) -> bool {
    paragraph.runs.iter().any(|run| !run.content().trim().is_empty())
}

fn shown(run: &Run) -> Box<dyn Iterator<Item = char> + '_> {
    match &run.kind {
        RunKind::Break => Box::new(std::iter::once('\n')),
        RunKind::Math { omml } => {
            let equation = omml::read_str(omml).map(|equation| math::to_linear(&equation.nodes));
            let text = equation.unwrap_or_else(|| run.text.clone());
            Box::new(text.chars().collect::<Vec<char>>().into_iter())
        }
        RunKind::Text | RunKind::Field { .. } => Box::new(run.text.chars()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deckcraft_engine::model::text::TextBody;
    use deckcraft_engine::model::Slide;

    fn notes(text: &str) -> Vec<String> {
        view_of(TextBody::from_text(text)).notes(0)
    }

    fn view_of(notes: TextBody) -> SlidesView {
        let slide = Slide {
            notes,
            ..Slide::default()
        };
        let slides = Presentation {
            slides: vec![slide.into()],
            ..Presentation::default()
        };
        SlidesView::new(Arc::new(slides), None, 1, None, None)
    }

    #[test]
    fn endless_notes_are_cut_off() {
        let half = "ä".repeat(MOST_NOTES / 2);
        let long = notes(&format!("{half}\n{half}ab\nc"));
        assert_eq!(long, [half.clone(), half.clone()]);
        assert_eq!(notes(&format!("{half}\nb\n{half}")).len(), 3);
        assert_eq!(notes(&"a\n".repeat(MOST_NOTES * 2)).len(), MOST_NOTES);
    }

    #[test]
    fn an_equation_keeps_its_fraction() {
        let half = "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">\
            <m:f><m:num><m:r><m:t>1</m:t></m:r></m:num><m:den><m:r><m:t>2</m:t></m:r></m:den></m:f></m:oMath>";
        let equation = |omml: &str| Run {
            text: "12".to_owned(),
            kind: RunKind::Math {
                omml: omml.to_owned(),
            },
            ..Run::new("")
        };
        let mut text = TextBody::from_text("Half is ");
        text.paragraphs[0].runs.push(equation(half));
        text.paragraphs[0].runs.push(equation("broken"));
        assert_eq!(view_of(text).notes(0), ["Half is 1/212"]);
    }

    #[test]
    fn a_right_to_left_paragraph_starts_on_the_right() {
        let mut text = TextBody::from_text("PDF\nPDF");
        text.paragraphs[1].props.rtl = Some(true);
        assert_eq!(view_of(text).notes(0), ["PDF", "\u{200f}PDF"]);
    }
}
