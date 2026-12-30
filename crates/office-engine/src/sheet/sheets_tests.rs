// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit::{self, highest_sheet_id, set_cell, sheet_name_problem, use_tool};
use super::edit_tests::{book, session, text};
use super::sketch::Sketch;
use super::BookView;
use crate::session::Change;
use gridcraft_engine::core::CellRef;
use gridcraft_engine::model::preserved::{Preserved, PreservedSheet};
use gridcraft_engine::model::{Cell, Formula, Sheet, SheetProtection, Visibility, Workbook};
use gridcraft_engine::Session;
use serde_json::json;
use std::sync::Arc;

fn change_sheets(session: &mut Session, page: usize, tool: &str, value: &str) -> Result<(), String> {
    let mut highest = highest_sheet_id(book(session));
    edit::change_sheets(session, page, tool, value, &mut highest)
}

fn with_sheets(book: &mut Workbook) {
    let mut hidden = Sheet::new("Hidden");
    hidden.visibility = Visibility::Hidden;
    book.sheets.push(Arc::new(hidden));
    book.sheets.push(Arc::new(Sheet::new("Costs")));
}

fn costs() -> Session {
    let mut session = session(with_sheets);
    set_cell(&mut session, 1, "B2", "7").unwrap();
    set_cell(&mut session, 0, "A1", "=Costs!B2*2").unwrap();
    session
}

fn view(session: &Session) -> BookView {
    BookView::new(Arc::clone(book(session)), 1024)
}

fn names(session: &Session) -> Vec<String> {
    let view = view(session);
    (0..view.page_count())
        .map(|page| view.page_name(page).to_owned())
        .collect()
}

fn ids(session: &Session) -> Vec<Option<u64>> {
    let view = view(session);
    (0..view.page_count()).map(|page| view.page_id(page)).collect()
}

fn formula(session: &Session, cell: &str) -> String {
    let sheet = book(session).sheet(0).unwrap();
    let cell = sheet.cell(CellRef::parse(cell).unwrap()).unwrap();
    cell.formula.as_ref().unwrap().text.clone()
}

fn undo(session: &mut Session) {
    session.execute("edit.undo", json!({})).unwrap();
}

#[test]
fn a_new_sheet_comes_right_after_the_one_shown() {
    let mut session = costs();
    let before = ids(&session);
    change_sheets(&mut session, 0, "add", "").unwrap();
    assert_eq!(names(&session), ["Sheet1", "Sheet2", "Costs"]);
    let after = ids(&session);
    assert_eq!([after[0], after[2]], [before[0], before[1]]);
    assert!(after[1].is_some() && !before.contains(&after[1]));
    assert_eq!(text(book(&session), 0, "A1"), "14");
    undo(&mut session);
    assert_eq!(ids(&session), before);
}

#[test]
fn a_renamed_sheet_keeps_its_formulas_and_its_place() {
    let mut session = costs();
    let before = ids(&session);
    change_sheets(&mut session, 1, "rename", " My costs ").unwrap();
    assert_eq!(names(&session), ["Sheet1", "My costs"]);
    assert_eq!(ids(&session), before);
    assert_eq!(formula(&session, "A1"), "'My costs'!B2*2");
    assert_eq!(text(book(&session), 0, "A1"), "14");
    undo(&mut session);
    assert_eq!(names(&session), ["Sheet1", "Costs"]);
}

#[test]
fn a_deleted_sheet_comes_back_as_it_was() {
    let mut session = costs();
    let before = ids(&session);
    change_sheets(&mut session, 1, "delete", "").unwrap();
    assert_eq!(names(&session), ["Sheet1"]);
    assert_eq!(view(&session).page_id(1), None);
    assert_eq!(text(book(&session), 0, "A1"), "#REF!");
    undo(&mut session);
    assert_eq!(ids(&session), before);
    assert_eq!(text(book(&session), 0, "A1"), "14");
}

#[test]
fn the_last_sheet_one_can_see_stays() {
    let mut session = costs();
    change_sheets(&mut session, 0, "delete", "").unwrap();
    assert!(change_sheets(&mut session, 0, "delete", "").is_err());
    assert_eq!(names(&session), ["Costs"]);
}

#[test]
fn unknown_sheets_and_tools_are_refused() {
    let mut session = costs();
    for (page, tool) in [(2, "add"), (2, "rename"), (2, "delete"), (0, "move")] {
        assert!(
            change_sheets(&mut session, page, tool, "New").is_err(),
            "{page} {tool}"
        );
    }
    assert_eq!(names(&session), ["Sheet1", "Costs"]);
}

#[test]
fn a_protected_workbook_keeps_its_sheets() {
    let mut session = session(|book| {
        with_sheets(book);
        book.protected_structure = true;
    });
    for tool in ["add", "rename", "delete"] {
        assert!(change_sheets(&mut session, 0, tool, "New").is_err(), "{tool}");
    }
    assert_eq!(names(&session), ["Sheet1", "Costs"]);
}

#[test]
fn a_name_is_checked_before_it_is_given() {
    let mut session = costs();
    change_sheets(&mut session, 0, "rename", "\u{d6}ljy").unwrap();
    let problem = |name: &str| sheet_name_problem(book(&session), 1, name);
    for name in ["Costs", "costs", " Rent 2027 ", "\u{c4}iti", &"x".repeat(31)] {
        assert_eq!(problem(name), "", "{name}");
    }
    assert_eq!(problem(" "), "blank");
    for name in ["\u{d6}ljy", "\u{f6}ljy ", "hidden"] {
        assert_eq!(problem(name), "taken", "{name}");
    }
    for name in ["a/b", "[a]", "'a", "a'", "History", &"x".repeat(32)] {
        assert_eq!(problem(name), "refused", "{name}");
    }
}

#[test]
fn cut_cells_are_pasted_although_the_sheets_moved() {
    for (tool, page) in [("add", 2), ("rename", 1)] {
        let mut session = costs();
        use_tool(&mut session, 1, "B2", "cut", "").unwrap();
        change_sheets(&mut session, 0, tool, "New").unwrap();
        use_tool(&mut session, page, "D4", "pasteOwn", "7").unwrap();
        let sheet = book(&session).sheets.len() - 1;
        assert_eq!(text(book(&session), sheet, "D4"), "7", "{tool}");
        assert_eq!(text(book(&session), sheet, "B2"), "", "{tool}");
        assert_eq!(text(book(&session), 0, "A1"), "14", "{tool}");
    }
}

#[test]
fn values_typed_after_a_change_of_sheets_wait_for_the_real_ones() {
    let mut real = costs();
    let mut sketch = Sketch::new(1024);
    assert!(sketch.settle(0, Some(&view(&real))).is_none());
    let delete = Change::Sheets {
        page: 0,
        tool: "delete".to_owned(),
        value: String::new(),
    };
    assert!(sketch.step(1, delete).is_none());
    let typed = Change::Cell {
        page: 0,
        cell: "C3".to_owned(),
        input: "5".to_owned(),
    };
    assert!(sketch.step(2, typed).is_none());
    change_sheets(&mut real, 0, "delete", "").unwrap();
    let drawn = sketch.settle(1, Some(&view(&real))).unwrap();
    assert_eq!((drawn.last, drawn.book.page_name(0)), (2, "Costs"));
    assert_eq!(text(drawn.book.workbook(), 1, "C3"), "5");
}

#[test]
fn cut_cells_whose_sheet_is_deleted_are_pasted_as_text() {
    let mut session = costs();
    use_tool(&mut session, 1, "B2", "cut", "").unwrap();
    change_sheets(&mut session, 1, "delete", "").unwrap();
    use_tool(&mut session, 0, "D4", "pasteOwn", "7").unwrap();
    assert_eq!(text(book(&session), 0, "D4"), "7");
}

#[test]
fn cells_cut_or_copied_elsewhere_keep_their_look_when_a_sheet_goes() {
    for (from, page, how) in [(0, 1, "cut"), (1, 1, "copy")] {
        let mut session = costs();
        set_cell(&mut session, from, "C1", "8").unwrap();
        use_tool(&mut session, from, "C1", "bold", "").unwrap();
        use_tool(&mut session, from, "C1", how, "").unwrap();
        change_sheets(&mut session, page, "delete", "").unwrap();
        use_tool(&mut session, 0, "D4", "pasteOwn", "8").unwrap();
        let bold = view(&session).block(0, "D4", "D4").unwrap().bold;
        assert!(bold, "{how}");
    }
}

#[test]
fn a_sheet_follows_its_new_name_into_locked_cells() {
    let mut session = session(|book| {
        with_sheets(book);
        let first = book.sheet_mut(0).unwrap();
        first.set_cell(CellRef::new(0, 0), Cell::formula(Formula::new("Costs!B2*2")));
        first.protection = Some(SheetProtection::default());
    });
    assert!(set_cell(&mut session, 0, "A1", "5").is_err());
    change_sheets(&mut session, 1, "rename", "Rent").unwrap();
    assert_eq!(formula(&session, "A1"), "Rent!B2*2");
    change_sheets(&mut session, 1, "delete", "").unwrap();
    assert_eq!(names(&session), ["Sheet1"]);
    assert_eq!(text(book(&session), 0, "A1"), "#REF!");
    assert!(set_cell(&mut session, 0, "A1", "5").is_err());
}

#[test]
fn a_new_sheet_never_takes_the_number_of_a_deleted_one() {
    let mut session = session(|book| {
        with_sheets(book);
        for (sheet, id) in [(0, 4), (1, 2), (2, 9)] {
            book.sheet_mut(sheet).unwrap().file_id = id;
        }
    });
    let mut highest = highest_sheet_id(book(&session));
    let mut change = |page, tool: &str| edit::change_sheets(&mut session, page, tool, "", &mut highest);
    change(1, "delete").unwrap();
    change(0, "add").unwrap();
    change(1, "delete").unwrap();
    change(0, "add").unwrap();
    assert_eq!(highest, 11);
    let numbers: Vec<u32> = book(&session).sheets.iter().map(|sheet| sheet.file_id).collect();
    assert_eq!(numbers, [4, 11, 2]);
}

#[test]
fn numbers_excel_does_not_know_are_not_given() {
    let mut session = costs();
    let mut highest = 65_533;
    for expected in [65_534, 0] {
        edit::change_sheets(&mut session, 0, "add", "", &mut highest).unwrap();
        assert_eq!(book(&session).sheet(1).unwrap().file_id, expected);
    }
}

#[test]
fn a_kept_chart_sheet_keeps_its_number() {
    let mut book = Workbook::new();
    book.sheet_mut(0).unwrap().file_id = 3;
    let chart = PreservedSheet {
        sheet_id: 7,
        ..PreservedSheet::default()
    };
    book.preserved = Some(Arc::new(Preserved {
        sheets: vec![chart],
        ..Preserved::default()
    }));
    assert_eq!(highest_sheet_id(&book), 7);
}
