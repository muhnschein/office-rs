use crate::doc::Raster;
use std::sync::Arc;
use wordcraft_engine::Session;
use wordcraft_layout::DocLayout;
use wordcraft_render::{RenderOptions, render_page};

pub struct WordDoc {
    session: Session,
    layout: Arc<DocLayout>,
    pub parse_ms: f64,
    pub layout_ms: f64,
}

impl WordDoc {
    pub fn open(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let start = std::time::Instant::now();
        let doc = wordcraft_engine::io::open_bytes(name, bytes)?;
        let mut session = Session::new(doc);
        session.view.proofing = std::env::var_os("SPIKE_PROOF").is_some();
        let parse_ms = start.elapsed().as_secs_f64() * 1e3;
        let start = std::time::Instant::now();
        let layout = session.layout();
        let layout_ms = start.elapsed().as_secs_f64() * 1e3;
        Ok(Self { session, layout, parse_ms, layout_ms })
    }

    pub fn page_count(&self) -> usize {
        self.layout.pages.len()
    }

    pub fn page_size(&self, page: usize) -> (f32, f32) {
        self.layout.pages.get(page).map_or((1.0, 1.0), |p| (p.w, p.h))
    }

    pub fn render(&self, page: usize, width: u32) -> Raster {
        let Some(p) = self.layout.pages.get(page) else {
            return Raster { width: 0, height: 0, rgba: vec![] };
        };
        let scale = width as f32 / p.w.max(1.0);
        let r = render_page(&self.session.doc, p, scale, &RenderOptions::default());
        Raster { width: r.width, height: r.height, rgba: r.pixels }
    }

    pub fn type_character(&mut self) -> Result<(f64, f64), String> {
        let start = std::time::Instant::now();
        self.session
            .run("text.insert", &serde_json::json!({"text": "x"}))
            .map_err(|e| e.to_string())?;
        let edit = start.elapsed().as_secs_f64() * 1e3;
        let start = std::time::Instant::now();
        self.layout = self.session.layout();
        Ok((edit, start.elapsed().as_secs_f64() * 1e3))
    }

    pub fn save(&self) -> Result<Vec<u8>, String> {
        wordcraft_engine::io::save_bytes("out.docx", &self.session.doc)
    }
}
