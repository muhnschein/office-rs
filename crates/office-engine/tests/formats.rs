// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic)]
use office_core::numbers::pixels;
use office_core::tiles::{Tile, TILE};
use office_core::{Format, Limits};
use office_engine::{resave, view_of, Failure, Note, Place, View};
use std::path::Path;

const EXCEL_97: [u8; 6] = [0x09, 0x08, 0x10, 0x00, 0x00, 0x06];
const EXCEL_95: [u8; 6] = [0x09, 0x08, 0x10, 0x00, 0x00, 0x05];

fn sample(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/documents")
            .join(name),
    )
    .unwrap()
}

fn open(name: &str) -> View {
    view_of(name, &sample(name), Limits::for_memory(0)).unwrap()
}

fn rtf(body: &str) -> Vec<u8> {
    format!("{{\\rtf1 {body}\\par}}").into_bytes()
}

fn failure(name: &str, bytes: &[u8]) -> Failure {
    match view_of(name, bytes, Limits::for_memory(0)) {
        Err(failure) => failure,
        Ok(_) => panic!("{name} opens"),
    }
}

fn words(view: &View) -> String {
    view.place(0, (0.0, 0.0), view.page_size(0)).unwrap().text
}

fn cell(view: &View, page: usize, name: &str) -> Place {
    let (width, height) = view.page_size(page);
    let middle = |lines: Vec<office_engine::Line>, name: &str| {
        let line = lines.into_iter().find(|line| line.name == name).unwrap();
        line.start + line.size / 2.0
    };
    let (column, row) = name.split_at(1);
    let at = (
        middle(view.columns(page, 0.0, width), column),
        middle(view.rows(page, 0.0, height), row),
    );
    view.place(page, at, at).unwrap()
}

fn colour_at(view: &View, page: usize, x: u32, y: u32) -> [u8; 4] {
    let tile = Tile {
        column: x / TILE,
        row: y / TILE,
    };
    view.paint(page, 1.0, tile).pixel(x % TILE, y % TILE).unwrap()
}

#[test]
fn every_text_format_shows_the_same_words() {
    for name in ["notes.odt", "notes.doc", "notes.rtf"] {
        let shown = words(&open(name));
        for part in [
            "Beekeeping notes",
            "The hives in the orchard were opened in April. Both queens are laying.",
            "Honey is weighed after each harvest",
            "14 kg",
            "Last line.",
        ] {
            assert!(shown.contains(part), "{part} in {name}: {shown}");
        }
    }
    assert_eq!(
        words(&open("hives.txt")).trim_end(),
        "Beekeeping notes\n\nThe queen is laying \u{2014} caf\u{e9}."
    );
}

#[test]
fn sheets_of_other_formats_show_their_cells() {
    let old = open("budget.xls");
    assert_eq!((old.page_count(), old.page_name(1)), (2, "Rows"));
    let sum = cell(&old, 0, "D3");
    assert_eq!(
        (sum.text.as_str(), sum.input.as_str()),
        ("1,640.00 \u{20ac}", "=B3+C3")
    );
    let list = open("hives.csv");
    assert_eq!(cell(&list, 0, "A2").text, "North");
    assert_eq!(cell(&list, 0, "B2").text, "14");
}

#[test]
fn a_csv_shows_its_fields_as_they_are() {
    let fields = [
        "03.04.2026",
        "03/04/2026",
        "01067",
        "00491701234567",
        "1234567890123456789",
    ];
    let view = view_of("a.csv", fields.join(";").as_bytes(), Limits::for_memory(0)).unwrap();
    assert_eq!(view.note, None);
    for (name, field) in ["A1", "B1", "C1", "D1", "E1"].into_iter().zip(fields) {
        assert_eq!(cell(&view, 0, name).text, field);
    }
}

#[test]
fn an_ods_shows_values_only_and_says_so() {
    let view = open("budget.ods");
    let sum = cell(&view, 0, "D3");
    assert_eq!((sum.text.as_str(), sum.input.as_str()), ("1640", "1640"));
    for name in ["budget.ods", "budget.xlsx", "budget.csv"] {
        let view = view_of(name, &sample("budget.ods"), Limits::for_memory(0)).unwrap();
        assert_eq!(view.note, Some(Note::ValuesOnly), "{name}");
        assert_eq!(
            resave(name, &sample("budget.ods")),
            Err(Failure::Refused),
            "{name}"
        );
    }
}

#[test]
fn slides_of_an_old_presentation_are_drawn() {
    let view = open("talk.ppt");
    assert_eq!(view.page_count(), 2);
    let (width, height) = view.page_size(1);
    let (x, y) = (pixels(width) / 4, pixels(height) / 4);
    assert_eq!(colour_at(&view, 1, x, y), [0xF2, 0xB1, 0x34, 255]);
    assert_eq!(colour_at(&view, 1, pixels(width) - 9, y), [255; 4]);
}

#[test]
fn columns_without_a_width_in_the_file_grow_with_their_content_up_to_a_limit() {
    let long = "honey ".repeat(100);
    let list = format!("9,2026-03-14,{long}\n");
    let view = view_of("a.csv", list.as_bytes(), Limits::for_memory(0)).unwrap();
    let columns = view.columns(0, 0.0, view.page_size(0).0);
    let [short, date, wide, empty] = [0, 1, 2, 3].map(|at| columns[at].size);
    assert!((short - empty).abs() < 1e-9);
    assert!(short < date && date < wide, "{short} {date} {wide}");
    assert!(wide < 5.0 * empty, "{wide} {empty}");
    let ods = open("budget.ods");
    let columns = ods.columns(0, 0.0, ods.page_size(0).0);
    assert!(columns[0].size > columns[5].size);
}

#[test]
fn an_old_or_plain_file_is_saved_in_the_new_format() {
    for (name, saved_as) in [
        ("notes.doc", "a.docx"),
        ("notes.rtf", "a.docx"),
        ("hives.txt", "a.docx"),
        ("budget.xls", "a.xlsx"),
        ("hives.csv", "a.xlsx"),
        ("talk.ppt", "a.pptx"),
    ] {
        let written = resave(name, &sample(name)).unwrap();
        assert!(written.starts_with(b"PK"), "{name}");
        let again = view_of(saved_as, &written, Limits::for_memory(0)).unwrap();
        let before = open(name);
        assert_eq!(again.page_count(), before.page_count(), "{name}");
        match Format::of_file_name(saved_as) {
            Some(Format::Docx) => assert_eq!(words(&again), words(&before), "{name}"),
            Some(Format::Xlsx) => assert_eq!(cell(&again, 0, "B2").text, cell(&before, 0, "B2").text),
            _ => assert_eq!(colour_at(&again, 1, 180, 150), colour_at(&before, 1, 180, 150)),
        }
    }
}

#[test]
fn a_note_tells_what_a_file_holds_but_the_page_does_not_show() {
    let view = |text: &str| view_of("a.rtf", &rtf(text), Limits::for_memory(0)).unwrap();
    assert_eq!(view("{\\header Orchard}Honey").note, Some(Note::PartsHidden));
    assert_eq!(view("Honey").note, None);
    let footnote = view("Honey{\\footnote Weighed in dry}");
    let (width, height) = footnote.page_size(0);
    let line = |y: u32| footnote.place(0, (0.0, f64::from(y)), (width, f64::from(y)));
    let mut lines = (0..pixels(height)).filter_map(line);
    assert!(lines.any(|line| line.text.contains("Weighed in dry")));
    assert_eq!(footnote.note, None);
    assert_eq!(open("figures.odt").note, Some(Note::PartsHidden));
    assert_eq!(open("budget.xls").note, Some(Note::OldSheet));
    assert_eq!(open("damaged.pptx").note, Some(Note::PartsMissing));
    for name in ["hives.txt", "hives.csv", "budget.xlsx", "talk.pptx", "talk.ppt"] {
        assert_eq!(open(name).note, None, "{name}");
    }
}

#[test]
fn a_file_that_cannot_be_opened_is_told_by_its_reason() {
    for name in ["locked.odt", "locked.xls"] {
        assert_eq!(failure(name, &sample(name)), Failure::Locked, "{name}");
    }
    let mut old = sample("budget.xls");
    let marks: Vec<usize> = (0..old.len() - 6)
        .filter(|at| old[*at..].starts_with(&EXCEL_97))
        .collect();
    assert!(!marks.is_empty());
    for at in marks {
        old[at..at + 6].copy_from_slice(&EXCEL_95);
    }
    assert_eq!(failure("budget.xls", &old), Failure::TooOld);
    assert_eq!(
        failure("a.xls", &[9, 0, 4, 0, 2, 0, 16, 0, 9, 9]),
        Failure::TooOld
    );
    assert_eq!(failure("a.xls", b"no\0workbook"), Failure::Damaged);
    view_of("a.xls", b"a table\tas text", Limits::for_memory(0)).unwrap();
    let wide: Vec<u8> = "\u{feff}a\tb".encode_utf16().flat_map(u16::to_le_bytes).collect();
    view_of("a.xls", &wide, Limits::for_memory(0)).unwrap();
    assert_eq!(failure("vast.ods", &sample("vast.ods")), Failure::TooLarge);
    assert_eq!(failure("talk.odp", b"PK"), Failure::NotYet);
    assert_eq!(failure("photo.jpg", b"PK"), Failure::Unknown);
    for format in Format::ALL {
        let name = format!("A.{}", format.extension().to_uppercase());
        assert_eq!(failure(&name, b""), Failure::Empty, "{name}");
    }
}

#[test]
fn the_name_of_a_damaged_file_does_not_change_the_reason() {
    for format in ["docx", "odt", "doc", "xlsx", "ods", "xls", "pptx", "ppt"] {
        for reason in ["encrypted password", "BIFF5", "too large"] {
            let name = format!("{reason}.{format}");
            assert_eq!(failure(&name, b"PK\x03\x04 broken"), Failure::Damaged, "{name}");
        }
    }
}
