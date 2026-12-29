// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used)]
use office_engine::add_fonts;
use std::path::Path;
use std::sync::Arc;
use wordcraft_engine::doc::Block;
use wordcraft_engine::Session;
use wordcraft_layout::{Placed, ViewMode};

const CALIBRI: (f32, f32) = (188.56, 12.207);
const CAMBRIA: (f32, f32) = (199.03, 11.72);

fn shipped(family: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/fonts");
    std::fs::read(folder.join(format!("{}/{family}-Regular.ttf", family.to_lowercase()))).unwrap()
}

fn wide(name: &str) -> Vec<u8> {
    name.encode_utf16().flat_map(u16::to_be_bytes).collect()
}

fn renamed(font: &[u8], from: &str, to: &str) -> Vec<u8> {
    let (from, to) = (wide(from), wide(to));
    let mut font = font.to_vec();
    let mut at = 0;
    while at + from.len() <= font.len() {
        if font[at..].starts_with(&from) {
            font[at..at + to.len()].copy_from_slice(&to);
        }
        at += 1;
    }
    font
}

fn line_sizes(fonts: [&str; 2]) -> Vec<(f32, f32)> {
    let file = include_bytes!("../../../tests/documents/fonts.docx");
    let mut document = wordcraft_engine::io::open_bytes("fonts.docx", file).unwrap();
    for (block, font) in document.body.iter_mut().zip(fonts) {
        if let Block::Para(paragraph) = Arc::make_mut(block) {
            paragraph.runs[0].props.font = Some(font.into());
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
    for (family, name) in [("Carlito", "Zarlito"), ("Caladea", "Zaladea")] {
        std::fs::create_dir(folder.path().join(name)).unwrap();
        let file = folder.path().join(name).join("Regular.ttf");
        std::fs::write(file, renamed(&shipped(family), family, name)).unwrap();
    }
    assert!(add_fonts(folder.path()));
    let lines = line_sizes(["Zarlito", "Zaladea"]);
    same_size(lines[0], CALIBRI);
    same_size(lines[1], CAMBRIA);
    for name in ["Zarlito", "Zaladea"] {
        let on_slides = deckcraft_fonts::FontDb::global().document_face(name, "Regular");
        assert_eq!(on_slides.family, name);
    }
    assert!(!add_fonts(folder.path()));
}
