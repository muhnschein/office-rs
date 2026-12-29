// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::raster::Raster;
use deckcraft_engine::model::Presentation;
use deckcraft_engine::render::{render_slide, RenderOpts};
use office_core::tiles::Area;

const MOST_NOTES: usize = 20_000;

pub struct SlidesView {
    slides: Presentation,
}

impl SlidesView {
    pub fn new(slides: Presentation) -> SlidesView {
        SlidesView { slides }
    }

    pub fn page_count(&self) -> usize {
        self.slides.slides.len()
    }

    pub fn page_size(&self) -> (f64, f64) {
        (self.slides.slide_size.width, self.slides.slide_size.height)
    }

    pub fn notes(&self, page: usize) -> Vec<String> {
        let Some(slide) = self.slides.slides.get(page) else {
            return Vec::new();
        };
        let mut left = MOST_NOTES;
        let paragraphs = slide.notes.paragraphs.iter();
        paragraphs
            .map(|paragraph| paragraph.text().replace('\u{b}', "\n"))
            .filter(|text| !text.trim().is_empty())
            .map_while(|text| {
                let shown: String = text.chars().take(left).collect();
                left -= shown.chars().count();
                (!shown.is_empty()).then_some(shown)
            })
            .collect()
    }

    pub fn show_from(&self, page: usize) -> Vec<usize> {
        let slides = self.slides.slides.iter().enumerate();
        slides
            .filter(|(index, slide)| *index == page || !slide.hidden)
            .map(|(index, _)| index)
            .collect()
    }

    pub fn paint(&self, page: usize, zoom: f64, area: &Area) -> Raster {
        let options = RenderOpts {
            scale: zoom,
            offset: (-area.x, -area.y),
            size: Some((area.width as u32, area.height as u32)),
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

#[cfg(test)]
mod tests {
    use super::*;
    use deckcraft_engine::model::text::TextBody;
    use deckcraft_engine::model::Slide;

    fn notes(text: &str) -> Vec<String> {
        let slide = Slide {
            notes: TextBody::from_text(text),
            ..Slide::default()
        };
        let slides = Presentation {
            slides: vec![slide.into()],
            ..Presentation::default()
        };
        SlidesView::new(slides).notes(0)
    }

    #[test]
    fn endless_notes_are_cut_off() {
        let half = "ä".repeat(MOST_NOTES / 2);
        let long = notes(&format!("{half}\n{half}ab\nc"));
        assert_eq!(long, [half.clone(), half.clone()]);
        assert_eq!(notes(&format!("{half}\nb\n{half}")).len(), 3);
        assert_eq!(notes(&"a\n".repeat(MOST_NOTES * 2)).len(), MOST_NOTES);
    }
}
