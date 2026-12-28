use std::path::Path;

pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub enum Doc {
    #[cfg(feature = "word")]
    Word(crate::word::WordDoc),
    #[cfg(feature = "grid")]
    Grid(crate::grid::GridDoc),
    #[cfg(feature = "deck")]
    Deck(Box<crate::deck::DeckDoc>),
}

impl Doc {
    pub fn open(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let name = path.to_string_lossy();
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            #[cfg(feature = "word")]
            "docx" | "doc" | "odt" | "rtf" => crate::word::WordDoc::open(&name, &bytes).map(Doc::Word),
            #[cfg(feature = "grid")]
            "xlsx" | "xls" | "ods" | "csv" => crate::grid::GridDoc::open(&name, &bytes).map(Doc::Grid),
            #[cfg(feature = "deck")]
            "pptx" | "ppt" => crate::deck::DeckDoc::open(&name, &bytes).map(|d| Doc::Deck(Box::new(d))),
            other => Err(format!("no engine for .{other}")),
        }
    }

    pub fn page_count(&self) -> usize {
        match self {
            #[cfg(feature = "word")]
            Doc::Word(d) => d.page_count(),
            #[cfg(feature = "grid")]
            Doc::Grid(d) => d.page_count(),
            #[cfg(feature = "deck")]
            Doc::Deck(d) => d.page_count(),
        }
    }

    pub fn page_size(&self, page: usize) -> (f32, f32) {
        match self {
            #[cfg(feature = "word")]
            Doc::Word(d) => d.page_size(page),
            #[cfg(feature = "grid")]
            Doc::Grid(d) => d.page_size(page),
            #[cfg(feature = "deck")]
            Doc::Deck(d) => d.page_size(page),
        }
    }

    pub fn render(&self, page: usize, width: u32) -> Raster {
        match self {
            #[cfg(feature = "word")]
            Doc::Word(d) => d.render(page, width),
            #[cfg(feature = "grid")]
            Doc::Grid(d) => d.render(page, width),
            #[cfg(feature = "deck")]
            Doc::Deck(d) => d.render(page, width),
        }
    }
}
