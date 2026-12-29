// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::raster::Raster;
use deckcraft_engine::model::Presentation;
use deckcraft_engine::render::{render_slide, RenderOpts};
use office_core::tiles::Area;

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
