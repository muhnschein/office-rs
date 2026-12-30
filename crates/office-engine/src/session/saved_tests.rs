// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use gridcraft_engine::core::CellRef;
use gridcraft_engine::core::{CellError, RangeRef, Value};
use gridcraft_engine::model::{CalcMode, Cell, DefinedName, Formula, Workbook};
use gridcraft_engine::{DocState, Trust};

const NEW_YEAR_2025: f64 = 45658.0;

fn at(cell: &str) -> CellRef {
    CellRef::parse(cell).unwrap()
}

fn number(number: f64) -> Value {
    Value::Number(number)
}

fn is_recent(value: &Value) -> bool {
    matches!(value, Value::Number(day) if *day > NEW_YEAR_2025)
}

fn put(book: &mut Workbook, cell: &str, formula: &str, result: Value) {
    let formula = Cell::formula(Formula::new(formula));
    let cell_with_result = Cell {
        value: result,
        ..formula
    };
    book.sheet_mut(0).unwrap().set_cell(at(cell), cell_with_result);
}

fn named(name: &str, formula: &str) -> DefinedName {
    DefinedName {
        name: name.to_owned(),
        scope: None,
        formula: formula.to_owned(),
        comment: String::new(),
        hidden: false,
    }
}

fn book(numbers: &[(&str, f64)], formulas: &[(&str, &str, f64)]) -> Workbook {
    let mut book = Workbook::new();
    for (cell, value) in numbers {
        book.sheet_mut(0).unwrap().set_value(at(cell), number(*value));
    }
    for (cell, formula, result) in formulas {
        put(&mut book, cell, formula, number(*result));
    }
    book
}

fn open(book: &Workbook) -> Session {
    let bytes = gridcraft_engine::io::save_bytes(book, "book.xlsx").unwrap();
    Session::from_bytes("book.xlsx", &bytes, Limits::for_memory(0), &Locale::default()).unwrap()
}

fn take_over(book: Workbook) -> DocState {
    DocState::open_saved(book, None, "book".to_owned(), Trust::FromFile)
}

fn value(session: &Session, cell: &str) -> Value {
    match &session.open {
        Open::Book(session) => session.doc().unwrap().wb.sheet(0).unwrap().value(at(cell)),
        Open::Text(_) | Open::Slides(_) => panic!("not a workbook"),
    }
}

fn enter(session: &mut Session, cell: &str, input: &str) {
    let change = Change::Cell {
        page: 0,
        cell: cell.to_owned(),
        input: input.to_owned(),
    };
    session.step(1, &change).unwrap();
}

fn assert_shows(session: &Session, expected: &[(&str, f64)]) {
    for (cell, result) in expected {
        assert_eq!(value(session, cell), number(*result), "{cell}");
    }
}

#[test]
fn a_saved_result_shows_until_an_edit_reaches_it() {
    let mut session = open(&book(
        &[("A1", 1.0), ("A2", 5.0)],
        &[
            ("B1", "=A1+1", 99.0),
            ("C1", "=B1*2", 50.0),
            ("B2", "=A2+1", 77.0),
        ],
    ));
    assert_shows(&session, &[("B1", 99.0), ("C1", 50.0), ("B2", 77.0)]);
    enter(&mut session, "A1", "2");
    assert_shows(&session, &[("B1", 3.0), ("C1", 6.0), ("B2", 77.0)]);
}

#[test]
fn a_formula_nobody_here_can_calculate_keeps_its_saved_result() {
    let formulas = [
        ("B1", "='[1]Price list'!A1", 42.0),
        ("B2", "=[1]Prices!$B$2*2", 84.0),
        ("B3", "=MYMACRO(A1)", 7.0),
        ("B4", "=GETPIVOTDATA(\"Sum\",$A$9)", 9.0),
        ("B5", "=UnknownName", 12.0),
        ("C1", "=B1+A1", 43.0),
        ("C3", "=B3+A1", 8.0),
        ("C4", "=B4+A1", 10.0),
        ("C5", "=B5+A1", 13.0),
    ];
    let mut session = open(&book(&[("A1", 1.0)], &formulas));
    let saved = formulas.map(|(cell, _, result)| (cell, result));
    assert_shows(&session, &saved);
    enter(&mut session, "D1", "5");
    assert_shows(&session, &saved);
    enter(&mut session, "A1", "2");
    assert_shows(&session, &saved[..5]);
    assert_shows(&session, &[("C1", 44.0), ("C3", 9.0), ("C4", 11.0), ("C5", 14.0)]);
    let mut asks_for_all = book(&[("A1", 1.0)], &formulas);
    asks_for_all.calc.full_on_load = true;
    let document = take_over(asks_for_all);
    let sheet = document.wb.sheet(0).unwrap();
    for (cell, result) in saved {
        assert_eq!(sheet.value(at(cell)), number(result), "{cell}");
    }
}

#[test]
fn names_that_mean_something_are_calculated_after_an_edit() {
    let mut book = book(
        &[("A1", 1.0)],
        &[
            ("B1", "=Rate*A1", 99.0),
            ("B2", "=LET(x,A1,x+1)", 99.0),
            ("B3", "=UnknownName+A1", 99.0),
        ],
    );
    book.names_mut().push(named("Rate", "0.5"));
    let mut session = open(&book);
    enter(&mut session, "A1", "4");
    assert_shows(&session, &[("B1", 2.0), ("B2", 5.0), ("B3", 99.0)]);
}

#[test]
fn formulas_that_follow_the_clock_are_calculated_on_opening() {
    let mut book = book(
        &[("A1", 3.0)],
        &[
            ("B1", "=TODAY()", 1.0),
            ("B2", "=B1+1", 1.0),
            ("B3", "=INDIRECT(\"A1\")", 1.0),
            ("B4", "=A1", 99.0),
        ],
    );
    let session = open(&book);
    assert!(is_recent(&value(&session, "B1")));
    assert!(is_recent(&value(&session, "B2")));
    assert_shows(&session, &[("B3", 3.0), ("B4", 99.0)]);
    book.names_mut().push(named("Moment", "NOW()"));
    put(&mut book, "B1", "=Moment", number(1.0));
    assert!(is_recent(&value(&open(&book), "B1")));
}

#[test]
fn a_formula_saved_without_a_result_is_calculated_with_what_reads_it() {
    let mut book = book(
        &[("A1", 1.0)],
        &[
            ("C1", "=B1+1", 50.0),
            ("D1", "=A1+1", 99.0),
            ("E1", "=TODAY()", 1.0),
        ],
    );
    put(&mut book, "B1", "=A1+1", Value::Empty);
    let shown = |document: &DocState| {
        let sheet = document.wb.sheet(0).unwrap();
        ["B1", "C1", "D1"].map(|cell| sheet.value(at(cell)))
    };
    let document = take_over(book.clone());
    assert_eq!(shown(&document), [2.0, 3.0, 99.0].map(number));
    book.calc.mode = CalcMode::Manual;
    let document = take_over(book);
    assert_eq!(shown(&document), [2.0, 50.0, 99.0].map(number));
    assert_eq!(document.wb.sheet(0).unwrap().value(at("E1")), number(1.0));
}

#[test]
fn a_file_that_asks_for_it_is_calculated_in_full() {
    let mut book = book(
        &[("A1", 1.0)],
        &[("B1", "=A1+1", 99.0), ("B2", "='[1]Price list'!A1", 42.0)],
    );
    put(&mut book, "B3", "=A1+2", Value::Empty);
    let session = open(&book);
    assert_shows(&session, &[("B1", 2.0), ("B2", 42.0), ("B3", 3.0)]);
}

#[test]
fn saved_arrays_show_whole_until_an_edit_reaches_them() {
    let mut book = book(&[("A1", 1.0), ("A2", 2.0), ("A3", 3.0)], &[]);
    let arrays = [
        ("C1", "C1:C3", "=A1:A3*2", Some("C1:C3")),
        ("D1", "D1:D3", "=SEQUENCE(3)", None),
        ("E1", "E1:E3", "=MYMACRO(3)", Some("E1:E3")),
    ];
    for (cell, area, formula, array) in arrays {
        let mut formula = Formula::new(formula);
        formula.array = array.and_then(RangeRef::parse);
        formula.dynamic = array.is_none();
        let sheet = book.sheet_mut(0).unwrap();
        let anchor = Cell {
            value: number(20.0),
            ..Cell::formula(formula)
        };
        sheet.set_cell(at(cell), anchor);
        let area = RangeRef::parse(area).unwrap();
        sheet.spill_ranges.insert(at(cell), area);
        for (place, value) in area.iter().zip([20.0, 40.0, 60.0]).skip(1) {
            sheet.spill.insert(place, number(value));
        }
    }
    put(&mut book, "F1", "=SUM(C1:C3)", number(120.0));
    let mut session = open(&book);
    let saved = ["C", "D", "E"].map(|column| [1, 2, 3].map(|row| value(&session, &format!("{column}{row}"))));
    for column in saved {
        assert_eq!(column, [20.0, 40.0, 60.0].map(number));
    }
    enter(&mut session, "A2", "5");
    assert_shows(
        &session,
        &[
            ("C1", 2.0),
            ("C2", 10.0),
            ("C3", 6.0),
            ("F1", 18.0),
            ("D2", 40.0),
            ("E3", 60.0),
        ],
    );
}

fn put_array(book: &mut Workbook, area: &str, formula: &str, saved: &[f64]) {
    let area = RangeRef::parse(area).unwrap();
    let mut formula = Formula::new(formula);
    formula.array = Some(area);
    let sheet = book.sheet_mut(0).unwrap();
    let anchor = Cell {
        value: number(saved[0]),
        ..Cell::formula(formula)
    };
    sheet.set_cell(area.start, anchor);
    for (place, value) in area.iter().zip(saved).skip(1) {
        sheet.spill_ranges.insert(area.start, area);
        sheet.spill.insert(place, number(*value));
    }
}

#[test]
fn an_array_saved_without_part_of_it_is_calculated_on_opening() {
    let mut book = book(&[("A1", 1.0), ("A2", 2.0), ("A3", 3.0)], &[]);
    put_array(&mut book, "C1:C3", "=A1:A3*2", &[20.0]);
    put_array(&mut book, "D1:D3", "=A1:A3*2", &[20.0, 40.0]);
    put_array(&mut book, "E1:E3", "=A1:A3*2", &[20.0, 40.0, 60.0]);
    put_array(&mut book, "F1:F3", "=MYMACRO(A1:A3)", &[20.0, 40.0]);
    put_array(&mut book, "G1:XFD1048576", "=MYMACRO(A1)", &[20.0]);
    put(&mut book, "B1", "=SUM(C1:C3)", number(20.0));
    let document = take_over(book);
    let sheet = document.wb.sheet(0).unwrap();
    for (column, expected) in [
        ("B", [Some(12.0), None, None]),
        ("C", [2.0, 4.0, 6.0].map(Some)),
        ("D", [2.0, 4.0, 6.0].map(Some)),
        ("E", [20.0, 40.0, 60.0].map(Some)),
        ("F", [Some(20.0), Some(40.0), None]),
    ] {
        let shown = [1, 2, 3].map(|row| sheet.value(at(&format!("{column}{row}"))));
        assert_eq!(
            shown,
            expected.map(|value| value.map_or(Value::Empty, number)),
            "{column}"
        );
    }
}

#[test]
fn an_array_without_room_says_so_and_spreads_once_there_is_room() {
    let mut book = book(&[("A2", 5.0)], &[("C1", "=A2", 99.0)]);
    let mut formula = Formula::new("=SEQUENCE(3)");
    formula.dynamic = true;
    let blocked = Cell {
        value: Value::Error(CellError::Spill),
        ..Cell::formula(formula)
    };
    book.sheet_mut(0).unwrap().set_cell(at("A1"), blocked);
    let mut session = open(&book);
    assert_eq!(value(&session, "A1"), Value::Error(CellError::Spill));
    assert_shows(&session, &[("C1", 99.0)]);
    enter(&mut session, "A2", "");
    assert_shows(&session, &[("A1", 1.0), ("A2", 2.0), ("A3", 3.0)]);
}

#[test]
fn saving_writes_the_saved_results_back() {
    let formulas = [("B1", "=A1+1", 99.0), ("B2", "=MYMACRO(A1)", 7.0)];
    let mut session = open(&book(&[("A1", 1.0)], &formulas));
    enter(&mut session, "D1", "5");
    let written = session.open.to_bytes().unwrap();
    let again =
        Session::from_bytes("book.xlsx", &written, Limits::for_memory(0), &Locale::default()).unwrap();
    assert_shows(&again, &[("B1", 99.0), ("B2", 7.0), ("D1", 5.0)]);
}
