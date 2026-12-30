// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit::{set_cell, use_tool};
use super::edit_tests::{book, session, text};
use super::sketch::Sketch;
use super::BookView;
use crate::session::Change;
use gridcraft_engine::model::{LineInfo, Sheet, Visibility, Workbook};
use gridcraft_engine::Session;
use serde_json::json;
use std::sync::Arc;

fn view(session: &Session) -> BookView {
    BookView::new(Arc::clone(book(session)), 1024)
}

fn frozen(session: &Session, page: usize) -> Option<(f64, f64)> {
    view(session).frozen(page)
}

fn in_file(freeze: (u32, u32)) -> Session {
    session(|book| book.sheet_mut(0).unwrap().freeze = Some(freeze))
}

fn start_of(session: &Session, cell: &str) -> (f64, f64) {
    let area = view(session).block(0, cell, cell).unwrap().area;
    (area.x, area.y)
}

fn hidden() -> LineInfo {
    LineInfo {
        hidden: true,
        ..LineInfo::default()
    }
}

fn hidden_sheet_first(book: &mut Workbook) {
    let mut sheet = Sheet::new("Hidden");
    sheet.visibility = Visibility::Hidden;
    book.sheets.insert(0, Arc::new(sheet));
}

#[test]
fn rows_above_and_columns_left_of_the_held_cell_freeze() {
    let mut session = session(hidden_sheet_first);
    assert_eq!(frozen(&session, 0), None);
    use_tool(&mut session, 0, "C4:D9", "freezePanes", "C4").unwrap();
    assert_eq!(frozen(&session, 0), Some(start_of(&session, "C4")));
    assert_eq!(book(&session).sheet(1).unwrap().freeze, Some((3, 2)));
    use_tool(&mut session, 0, "C4:D9", "freezePanes", "D6").unwrap();
    assert_eq!(frozen(&session, 0), Some(start_of(&session, "D6")));
    use_tool(&mut session, 0, "B2", "unfreezePanes", "B2").unwrap();
    assert_eq!(frozen(&session, 0), None);
    assert_eq!(frozen(&session, 7), None);
}

#[test]
fn a_first_row_or_column_freezes_one_direction_and_the_first_cell_none() {
    let mut session = session(|_| {});
    use_tool(&mut session, 0, "A3", "freezePanes", "A3").unwrap();
    assert_eq!(frozen(&session, 0), Some((0.0, start_of(&session, "A3").1)));
    use_tool(&mut session, 0, "B1", "freezePanes", "B1").unwrap();
    assert_eq!(frozen(&session, 0), Some((start_of(&session, "B1").0, 0.0)));
    for cell in ["A1", "", "nowhere"] {
        assert!(use_tool(&mut session, 0, "C3", "freezePanes", cell).is_err());
    }
    assert_eq!(book(&session).sheet(0).unwrap().freeze, Some((0, 1)));
}

#[test]
fn freezing_and_unfreezing_can_be_taken_back() {
    let mut session = session(|_| {});
    use_tool(&mut session, 0, "B2", "freezePanes", "B2").unwrap();
    use_tool(&mut session, 0, "B2", "unfreezePanes", "").unwrap();
    session.execute("edit.undo", json!({})).unwrap();
    assert_eq!(frozen(&session, 0), Some(start_of(&session, "B2")));
    session.execute("edit.undo", json!({})).unwrap();
    assert_eq!(frozen(&session, 0), None);
}

#[test]
fn hidden_lines_take_no_room_in_the_frozen_part() {
    let mut session = in_file((3, 2));
    let (width, height) = frozen(&session, 0).unwrap();
    let doc = session.doc_mut().unwrap();
    let sheet = Arc::make_mut(&mut doc.wb).sheet_mut(0).unwrap();
    sheet.rows.insert(1, hidden());
    sheet.cols.insert(0, hidden());
    assert_eq!(frozen(&session, 0), Some((width / 2.0, height / 3.0 * 2.0)));
}

#[test]
fn frozen_parts_beyond_the_sheet_end_with_it() {
    for freeze in [(u32::MAX, u32::MAX), (1_048_575, 16_383)] {
        let session = in_file(freeze);
        assert_eq!(frozen(&session, 0), Some(view(&session).page_size(0)));
    }
}

#[test]
fn panes_freeze_at_once_and_later_typing_still_shows() {
    let mut real = session(|_| {});
    set_cell(&mut real, 0, "A1", "1").unwrap();
    let mut sketch = Sketch::new(1024);
    assert!(sketch.settle(0, Some(&view(&real))).is_none());
    let mut step = |number, tool: &str| {
        let change = Change::Area {
            page: 0,
            area: "B2".to_owned(),
            tool: tool.to_owned(),
            value: "B2".to_owned(),
        };
        sketch.step(number, change).unwrap().book.frozen(0)
    };
    assert_eq!(step(1, "freezePanes"), Some(start_of(&real, "B2")));
    assert_eq!(step(2, "unfreezePanes"), None);
    let typed = Change::Cell {
        page: 0,
        cell: "A1".to_owned(),
        input: "5".to_owned(),
    };
    let drawn = sketch.step(3, typed).unwrap();
    assert_eq!(text(drawn.book.workbook(), 0, "A1"), "5");
}
