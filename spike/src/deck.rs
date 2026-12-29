use crate::doc::Raster;
use deckcraft_engine::cmd::file::{open_checked, save_bytes};
use deckcraft_engine::{DocState, Session};
use deckcraft_engine::render::{RenderOpts, render_slide};

pub struct DeckDoc {
    session: Session,
    pub parse_ms: f64,
    pub lost: usize,
}

impl DeckDoc {
    fn pres(&self) -> &deckcraft_engine::model::Presentation {
        &self.session.documents()[0].doc
    }

    pub fn open(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let start = std::time::Instant::now();
        let (pres, damage) = open_checked(name, bytes).map_err(|e| e.to_string())?;
        let lost = damage.media.len() + damage.slides.len() + damage.warnings.len();
        let mut session = Session::with_new();
        *session.doc_mut().map_err(|e| e.to_string())? = DocState::new(pres, None, name.into());
        Ok(Self { session, parse_ms: start.elapsed().as_secs_f64() * 1e3, lost })
    }

    pub fn page_count(&self) -> usize {
        self.pres().slides.len()
    }

    pub fn page_size(&self, _page: usize) -> (f32, f32) {
        (self.pres().slide_size.width as f32, self.pres().slide_size.height as f32)
    }

    pub fn render(&self, page: usize, width: u32) -> Raster {
        let scale = f64::from(width) / self.pres().slide_size.width.max(1.0);
        let i = render_slide(self.pres(), page, &RenderOpts { scale, ..Default::default() });
        Raster { width: i.width, height: i.height, rgba: i.pixels }
    }

    pub fn save(&self) -> Result<Vec<u8>, String> {
        save_bytes(self.pres(), "pptx").map_err(|e| e.to_string())
    }

    pub fn start_typing(&mut self) -> Result<(), String> {
        let at = serde_json::json!({"rect": [50, 50, 400, 40]});
        self.session.execute("insert.textBox", &at).map(drop).map_err(|e| e.to_string())
    }

    pub fn type_character(&mut self) -> Result<(), String> {
        let text = serde_json::json!({"text": "x"});
        self.session.execute("text.insert", &text).map(drop).map_err(|e| e.to_string())
    }
}
