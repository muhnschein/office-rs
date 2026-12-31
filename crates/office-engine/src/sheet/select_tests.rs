// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit::use_tool;
use super::edit_tests::{book, typed};
use super::BookView;
use crate::session::view_of;
use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::io;
use gridcraft_engine::model::{LineInfo, Sheet, StyleId, Workbook};
use office_core::Limits;
use std::sync::Arc;

fn view(fill: impl FnOnce(&mut Sheet)) -> BookView {
    let mut book = Workbook::new();
    fill(book.sheet_mut(0).unwrap());
    BookView::new(Arc::new(book), 1024)
}

fn merge(sheet: &mut Sheet, areas: &[&str]) {
    let parsed = areas.iter().map(|area| RangeRef::parse(area).unwrap());
    sheet.merges.extend(parsed);
}

fn hide(sheet: &mut Sheet, rows: &[u32], columns: &[u32]) {
    let hidden = LineInfo {
        hidden: true,
        ..LineInfo::default()
    };
    sheet.rows.extend(rows.iter().map(|row| (*row, hidden)));
    sheet.cols.extend(columns.iter().map(|column| (*column, hidden)));
}

fn name(view: &BookView, from: &str, to: &str) -> String {
    view.block(0, from, to).unwrap().name
}

fn numbers(sheet: &mut Sheet, values: &[f64]) {
    for (row, value) in (0..).zip(values) {
        sheet.set_value(CellRef::new(row, 0), Value::Number(*value));
    }
}

#[test]
fn a_block_covers_the_cells_between_two_corners() {
    let view = view(|_| {});
    let block = view.block(0, "D5", "B2").unwrap();
    assert_eq!((block.name.as_str(), block.cells), ("B2:D5", 12));
    assert_eq!((block.first.as_str(), block.last.as_str()), ("B2", "D5"));
    let (first, last) = (
        view.block(0, "B2", "B2").unwrap(),
        view.block(0, "D5", "D5").unwrap(),
    );
    assert_eq!((first.name.as_str(), first.cells), ("B2", 1));
    assert_eq!((block.area.x, block.area.y), (first.area.x, first.area.y));
    assert_eq!(
        (block.area.right(), block.area.bottom()),
        (last.area.right(), last.area.bottom())
    );
    assert_eq!(block.number, "General");
    assert!(first.area.x > 0.0 && first.area.width > 0.0);
}

#[test]
fn a_block_tells_how_its_first_cell_looks_and_how_tall_it_is() {
    let mut session = typed(&[("B2", "1")]);
    use_tool(&mut session, 0, "B2", "bold", "").unwrap();
    use_tool(&mut session, 0, "B2", "columnWidth", "20").unwrap();
    let view = BookView::new(Arc::clone(book(&session)), 1024);
    let told = |from: &str, to: &str| {
        let block = view.block(0, from, to).unwrap();
        (block.bold, block.rows, block.column_width)
    };
    assert_eq!(told("C5", "B2"), (true, 4, 20.0));
    assert_eq!(told("A2", "B2"), (false, 1, 8.43));
}

#[test]
fn a_block_off_the_paper_is_none() {
    let view = view(|_| {});
    assert!(view.block(0, "A1", "nowhere").is_none());
    assert!(view.block(1, "A1", "A1").is_none());
    assert!(view.block(0, "A1000000", "A1000000").is_none());
}

#[test]
fn a_block_takes_in_the_merged_cells_it_touches() {
    let view = view(|sheet| merge(sheet, &["C3:D4", "B2:C2", "D4:F5"]));
    assert_eq!(name(&view, "B2", "B2"), "B2");
    let single = view.block(0, "C3", "C3").unwrap();
    assert_eq!((single.name.as_str(), single.cells), ("C3:F5", 12));
    assert_eq!(name(&view, "C2", "C3"), "B2:F5");
    assert_eq!(name(&view, "A1", "A2"), "A1:A2");
}

#[test]
fn a_merged_cell_counts_as_one() {
    let view = view(|sheet| merge(sheet, &["B2:C3"]));
    let block = view.block(0, "C3", "C3").unwrap();
    assert_eq!((block.name.as_str(), block.cells), ("B2", 1));
    assert_eq!((block.first.as_str(), block.last.as_str()), ("B2", "C3"));
}

#[test]
fn a_whole_column_stays_one_column_under_a_merged_title() {
    let view = view(|sheet| merge(sheet, &["A1:F1"]));
    let block = view.block(0, "B:B", "B:B").unwrap();
    assert_eq!((block.name.as_str(), block.first.as_str()), ("B:B", "B1"));
    assert!((block.area.height - view.page_size(0).1).abs() < 1e-9);
}

#[test]
fn a_file_full_of_overlapping_merges_is_not_followed_to_its_end() {
    let steps = 6_000_u32;
    let view = view(|sheet| {
        let step = |row: u32| RangeRef::new(CellRef::new(row, 0), CellRef::new(row + 1, 0));
        sheet.merges = (0..steps).rev().map(step).collect();
    });
    let last = view.block(0, "A1", "A1").unwrap().name;
    let row: u32 = last.trim_start_matches("A1:A").parse().unwrap();
    assert!(row > 2 && row < steps, "{last}");
}

#[test]
fn enter_goes_past_hidden_lines_both_ways() {
    let view = view(|sheet| hide(sheet, &[1, 2], &[1]));
    let beside = |cell, down, right| view.beside(0, cell, down, right);
    assert_eq!(beside("A1", 1, 0).as_deref(), Some("A4"));
    assert_eq!(beside("A4", -1, 0).as_deref(), Some("A1"));
    assert_eq!(beside("A1", 0, 1).as_deref(), Some("C1"));
    assert_eq!(beside("C1", 0, -1).as_deref(), Some("A1"));
    assert_eq!(beside("D6", 0, 0).as_deref(), Some("D6"));
}

#[test]
fn enter_leaves_a_merged_cell_and_enters_one_at_its_start() {
    let view = view(|sheet| merge(sheet, &["B2:C3", "B5:C6"]));
    let beside = |cell, down, right| view.beside(0, cell, down, right);
    assert_eq!(beside("B2", 1, 0).as_deref(), Some("B4"));
    assert_eq!(beside("B2", 0, 1).as_deref(), Some("D2"));
    assert_eq!(beside("C3", -1, 0).as_deref(), Some("B1"));
    assert_eq!(beside("C4", 1, 0).as_deref(), Some("B5"));
    assert_eq!(beside("D3", 0, -1).as_deref(), Some("B2"));
}

#[test]
fn enter_stops_at_the_edges_of_the_paper() {
    let view = view(|sheet| hide(sheet, &[0], &[0]));
    assert_eq!(view.beside(0, "B2", -1, 0), None);
    assert_eq!(view.beside(0, "B2", 0, -1), None);
    let last = view.rows(0, 0.0, f64::MAX).len() + 1;
    assert!(view.beside(0, &format!("B{}", last - 1), 1, 0).is_some());
    assert_eq!(view.beside(0, &format!("B{last}"), 1, 0), None);
    assert_eq!(view.beside(0, "nowhere", 1, 0), None);
}

#[test]
fn a_sum_adds_the_numbers_that_show() {
    let view = view(|sheet| {
        numbers(sheet, &[1.0, 20.0, 300.0]);
        sheet.set_value(CellRef::new(3, 0), Value::Text("4000".into()));
        hide(sheet, &[1], &[]);
    });
    assert_eq!(view.sum(0, "A1:B9").as_deref(), Some("301"));
    assert_eq!(view.sum(0, "A:A").as_deref(), Some("301"));
    assert_eq!(view.sum(0, "A1:A2"), None);
    assert_eq!(view.sum(0, "A4"), None);
}

#[test]
fn a_sum_takes_the_look_of_its_first_number() {
    let mut book = Workbook::new();
    let percent = |style: &mut gridcraft_engine::model::Style| {
        style.num_fmt = gridcraft_engine::model::NumFmt::new("0.0%");
    };
    let style = book.styles.derive(StyleId::default(), percent);
    let sheet = book.sheet_mut(0).unwrap();
    numbers(sheet, &[0.25, 0.5]);
    sheet.set_style(CellRef::new(0, 0), style);
    let view = BookView::new(Arc::new(book), 1024);
    assert_eq!(view.sum(0, "A1:A2").as_deref(), Some("75.0%"));
}

#[test]
fn a_sum_counts_what_a_formula_spills_once() {
    let session = typed(&[("A1", "=SEQUENCE(4)"), ("B1", "10")]);
    let view = BookView::new(Arc::clone(book(&session)), 1024);
    assert_eq!(view.sum(0, "A1:A4").as_deref(), Some("10"));
    assert_eq!(view.sum(0, "A1:B3").as_deref(), Some("16"));
}

#[test]
fn only_sheets_have_blocks() {
    let limits = Limits::for_memory(0);
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/documents/");
    let open =
        |name: &str| view_of(name, &std::fs::read(format!("{folder}{name}")).unwrap(), limits).unwrap();
    for name in ["letter.docx", "talk.pptx"] {
        let view = open(name);
        assert!(view.block(0, "A1", "A1").is_none() && view.sum(0, "A1:B9").is_none());
        assert!(view.beside(0, "A1", 1, 0).is_none() && !view.locked(0, "A1"));
        assert_eq!(view.decimal(), '.');
    }
    let sheet = open("budget.xlsx");
    assert_eq!(sheet.block(0, "B9", "A8").unwrap().name, "A8:B9");
    assert_eq!(sheet.beside(0, "A1", 1, 0).as_deref(), Some("A2"));
}

#[test]
fn the_decimal_mark_is_the_region_s() {
    let mut session = typed(&[]);
    assert_eq!(BookView::new(Arc::clone(book(&session)), 0).decimal(), '.');
    session.set_system_region(crate::region::tests::known("de_DE").region());
    assert_eq!(BookView::new(Arc::clone(book(&session)), 0).decimal(), ',');
    io::save_bytes(book(&session), "a.xlsx").unwrap();
}
