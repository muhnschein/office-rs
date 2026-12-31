// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::{create, SaveProblem};
use crate::saving::quietly;
use deckcraft_engine::model::defaults::blank_presentation;
use deckcraft_engine::model::Theme;
use office_core::DocumentKind;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use wordcraft_engine::doc::styles::{FontTheme, StyleSheet};
use wordcraft_engine::doc::CharProps;
use wordcraft_engine::proof::lang::normalize_tag;
use wordcraft_geom::Region;

const FONT: &str = "Calibri";
const WIDE_SLIDE: (f64, f64) = (960.0, 540.0);

pub fn create_blank(path: &Path, kind: DocumentKind, locale: &str) -> Result<(), SaveProblem> {
    let bytes = quietly(|| blank(kind, locale)).flatten();
    let bytes = bytes.ok_or(SaveProblem::Refused)?;
    create(path, |file| file.write_all(&bytes))
}

pub(crate) fn blank(kind: DocumentKind, locale: &str) -> Option<Vec<u8>> {
    match kind {
        DocumentKind::Text => blank_text(locale),
        DocumentKind::Sheet => blank_book(locale),
        DocumentKind::Slides => blank_slides(locale),
    }
}

fn blank_text(locale: &str) -> Option<Vec<u8>> {
    let mut session = wordcraft_engine::Session::new(wordcraft_engine::doc::Document::new());
    session.prefs.region = Some(locale.to_owned());
    session.set_editing_language(Some(locale));
    let mut document = session.normal_document();
    let language = document.styles.default_chr.lang.clone();
    let mut styles = StyleSheet::builtin_with_theme(&FontTheme {
        body: FONT.to_owned(),
        heading: FONT.to_owned(),
    });
    speak(&mut styles.default_chr, language);
    document.styles = Arc::new(styles);
    FONT.clone_into(&mut document.settings.major_font);
    FONT.clone_into(&mut document.settings.minor_font);
    wordcraft_engine::io::save_bytes("document.docx", &document).ok()
}

fn speak(letters: &mut CharProps, language: Option<String>) {
    let plain = language.as_deref().and_then(|tag| tag.split('-').next());
    match plain {
        Some("ar" | "dv" | "fa" | "he" | "ps" | "sd" | "ug" | "ur" | "yi") => letters.lang_bidi = language,
        Some("ja" | "ko" | "zh") => letters.lang_ea = language,
        _ => letters.lang = language,
    }
}

fn blank_book(locale: &str) -> Option<Vec<u8>> {
    let mut book = gridcraft_engine::model::Workbook::new();
    let (paper, ..) = Region::from_tag(locale).paper();
    for sheet in &mut book.sheets {
        paper.clone_into(&mut Arc::make_mut(sheet).print.paper);
    }
    gridcraft_engine::io::save_bytes(&book, "document.xlsx").ok()
}

fn blank_slides(locale: &str) -> Option<Vec<u8>> {
    let size = deckcraft_engine::geom::Size::new(WIDE_SLIDE.0, WIDE_SLIDE.1);
    let mut theme = Theme::default();
    FONT.clone_into(&mut theme.fonts.major.latin);
    FONT.clone_into(&mut theme.fonts.minor.latin);
    let mut slides = blank_presentation(size, theme, true);
    let language = normalize_tag(locale);
    for level in slides.default_text_style.levels.iter_mut().flatten() {
        level.run.lang.clone_from(&language);
    }
    deckcraft_engine::cmd::file::save_bytes(&slides, "pptx").ok()
}
