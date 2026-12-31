// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
use office_engine::add_fonts;
use std::path::Path;
use std::sync::Arc;
use wordcraft_engine::doc::Block;
use wordcraft_engine::Session;
use wordcraft_layout::{Placed, ViewMode};

const CALIBRI: (f32, f32) = (188.56, 12.207);
const CAMBRIA: (f32, f32) = (199.03, 11.72);

fn shipped(file: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/fonts");
    std::fs::read(folder.join(file)).unwrap()
}

fn renamed(file: &str, family: &str, style: &str) -> Vec<u8> {
    let mut font = shipped(file);
    let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
    let mut entries = (0..tables).map(|table| 12 + 16 * table);
    let entry = entries.find(|at| font[*at..].starts_with(b"name")).unwrap();
    let mut names = Vec::new();
    let mut words = Vec::new();
    let short = |length: usize| u16::try_from(length).unwrap();
    for (kind, word) in [(1, family), (2, style)] {
        let word: Vec<u8> = word.encode_utf16().flat_map(u16::to_be_bytes).collect();
        names.extend([3, 1, 0x409, kind, short(word.len()), short(words.len())]);
        words.extend(word);
    }
    let start = u32::try_from(font.len()).unwrap();
    let head = [0, 2, 6 + 2 * short(names.len())];
    font.extend(head.into_iter().chain(names).flat_map(u16::to_be_bytes));
    font.extend(words);
    let length = u32::try_from(font.len()).unwrap() - start;
    font[entry + 8..entry + 12].copy_from_slice(&start.to_be_bytes());
    font[entry + 12..entry + 16].copy_from_slice(&length.to_be_bytes());
    font
}

fn line_sizes(lines: &[(&str, &str)]) -> Vec<(f32, f32)> {
    let file = include_bytes!("../../../tests/documents/fonts.docx");
    let mut document = wordcraft_engine::io::open_bytes("fonts.docx", file).unwrap();
    for (block, (font, text)) in document.body.iter_mut().zip(lines.iter().copied()) {
        if let Block::Para(paragraph) = Arc::make_mut(block) {
            let mut props = paragraph.runs[0].props.clone();
            props.font = Some(font.into());
            paragraph.runs.clear();
            paragraph.text.clear();
            paragraph.insert_text(0, text, &props).unwrap();
        }
    }
    let mut session = Session::new(document);
    session.view.mode = ViewMode::Web;
    session.view.web_width = 1000.0;
    let layout = session.layout();
    let size = |item: &Placed| match item {
        Placed::Lines { para, .. } => {
            assert_eq!(para.lines.len(), 1);
            let width = para.clusters.iter().map(|cluster| cluster.adv).sum();
            Some((width, para.lines[0].height))
        }
        _ => None,
    };
    layout.pages[0].items.iter().filter_map(size).collect()
}

fn same_size(found: (f32, f32), wanted: (f32, f32)) {
    let near = (found.0 - wanted.0).abs() < 0.1 && (found.1 - wanted.1).abs() < 0.01;
    assert!(near, "{found:?}, not {wanted:?}");
}

#[test]
fn the_app_s_own_fonts_are_found_and_as_large_as_office_s() {
    let folder = tempfile::tempdir().unwrap();
    for (file, family, style) in [
        ("carlito/Carlito-Regular.ttf", "Like Calibri", "Regular"),
        ("caladea/Caladea-Regular.ttf", "Like Cambria", "Regular"),
        ("caladea/Caladea-Regular.ttf", "Caladea", "Regular"),
        ("caladea/Caladea-Bold.ttf", "Caladea", "Bold"),
        ("carlito/Carlito-Regular.ttf", "Liberation Serif", "Regular"),
        ("carlito/Carlito-Bold.ttf", "Liberation Serif", "Bold"),
    ] {
        let path = folder.path().join(format!("{family} {style}.ttf"));
        std::fs::write(path, renamed(file, family, style)).unwrap();
    }
    assert!(add_fonts(folder.path()));
    let words = "Hamburgefonstiv attention office 0123456789";
    let lines = line_sizes(&[("Like Calibri", words), ("Like Cambria", words)]);
    same_size(lines[0], CALIBRI);
    same_size(lines[1], CAMBRIA);
    let parts = line_sizes(&["Office", "ᵃ", "Officeᵃ"].map(|text| ("Like Calibri", text)));
    same_size((parts[0].0 + parts[1].0, parts[0].1), parts[2]);
    let on_slides = deckcraft_fonts::FontDb::global();
    for name in ["Like Calibri", "Like Cambria"] {
        assert_eq!(on_slides.document_face(name, "Regular").family, name);
    }
    letters_caladea_lacks_come_from_a_serif_font();
    assert!(!add_fonts(folder.path()));
}

fn letters_caladea_lacks_come_from_a_serif_font() {
    let serif = |style: &str| ("Liberation Serif".to_owned(), style.to_owned());
    let on_slides = deckcraft_fonts::FontDb::global();
    let in_text = wordcraft_fonts::FontDb::global();
    for (style, bold) in [("Regular", false), ("Bold", true)] {
        let caladea = in_text.face("Caladea", style);
        for letter in ['ж', 'λ', 'ệ'] {
            let one = in_text
                .fallback_styled(letter, caladea.id(), bold, false)
                .unwrap();
            assert_eq!((one.family.clone(), one.style.clone()), serif(style));
            let run = in_text
                .fallback_for_run(&[letter, 'a'], caladea.id(), bold, false)
                .unwrap();
            assert_eq!((run.family.clone(), run.style.clone()), serif(style));
            let cambria = on_slides.document_face("Cambria", style);
            assert_eq!(cambria.family, "Caladea");
            let slide = on_slides.cascade(&[letter], &[cambria], style);
            assert_eq!((slide.family.clone(), slide.style.clone()), serif(style));
        }
    }
}
