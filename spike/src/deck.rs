use crate::doc::Raster;
use deckcraft_engine::cmd::file::{open_checked, save_bytes};
use deckcraft_engine::model::Presentation;
use deckcraft_engine::render::{RenderOpts, render_slide};

pub struct DeckDoc {
    pres: Presentation,
    pub parse_ms: f64,
    pub lost: usize,
}

impl DeckDoc {
    pub fn open(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let start = std::time::Instant::now();
        let (pres, damage) = open_checked(name, bytes).map_err(|e| e.to_string())?;
        let lost = damage.media.len() + damage.slides.len() + damage.warnings.len();
        Ok(Self { pres, parse_ms: start.elapsed().as_secs_f64() * 1e3, lost })
    }

    pub fn page_count(&self) -> usize {
        self.pres.slides.len()
    }

    pub fn page_size(&self, _page: usize) -> (f32, f32) {
        (self.pres.slide_size.width as f32, self.pres.slide_size.height as f32)
    }

    pub fn render(&self, page: usize, width: u32) -> Raster {
        let scale = f64::from(width) / self.pres.slide_size.width.max(1.0);
        let i = render_slide(&self.pres, page, &RenderOpts { scale, ..Default::default() });
        Raster { width: i.width, height: i.height, rgba: i.pixels }
    }

    pub fn save(&self) -> Result<Vec<u8>, String> {
        save_bytes(&self.pres, "pptx").map_err(|e| e.to_string())
    }
}
