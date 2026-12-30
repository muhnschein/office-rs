// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use gridcraft_engine::core::{CellError, CellRef, RangeRef, Value};
use gridcraft_engine::model::{CalcMode, Cell, DefinedName, Formula, Sheet, Workbook};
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
    value_on(session, 0, cell)
}

fn value_on(session: &Session, sheet: usize, cell: &str) -> Value {
    match &session.open {
        Open::Book(session) => session.doc().unwrap().wb.sheet(sheet).unwrap().value(at(cell)),
        Open::Text(_) | Open::Slides(_) => panic!("not a workbook"),
    }
}

fn run(session: &mut Session, steps: &[(&str, serde_json::Value)]) {
    let Open::Book(session) = &mut session.open else {
        panic!("not a workbook");
    };
    for (command, parameters) in steps {
        session.execute(command, parameters.clone()).unwrap();
    }
}

fn reopened(session: &Session) -> Session {
    let written = session.written(&[]).unwrap().bytes;
    Session::from_bytes("book.xlsx", &written, Limits::for_memory(0), &Locale::default()).unwrap()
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
}

#[test]
fn results_of_a_file_that_asks_to_be_calculated_are_not_kept() {
    let mut book = book(
        &[("A1", 1.0)],
        &[
            ("B1", "=A1+1", 0.0),
            ("B2", "=MYUDF(A1)", 0.0),
            ("B3", "=[1]Prices!A1", 0.0),
        ],
    );
    book.calc.full_on_load = true;
    let document = take_over(book);
    let sheet = document.wb.sheet(0).unwrap();
    assert_eq!(sheet.value(at("B1")), number(2.0));
    assert_eq!(sheet.value(at("B2")), Value::Error(CellError::Name));
    assert_eq!(sheet.value(at("B3")), Value::Error(CellError::Name));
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
fn what_a_formula_looks_up_by_address_is_trusted_unless_something_was_calculated() {
    let mut book = book(
        &[("A1", 3.0)],
        &[
            ("B1", "=INDIRECT(\"A1\")", 99.0),
            ("B2", "=OFFSET(A1,0,0)", 98.0),
            ("B3", "=B1+1", 97.0),
            ("B4", "=INDIRECT(\"C1\")", 96.0),
            ("B5", "=Moved", 95.0),
        ],
    );
    book.names_mut().push(named("Moved", "OFFSET(Sheet1!$C$1,0,0)"));
    let mut session = open(&book);
    assert_shows(
        &session,
        &[
            ("B1", 99.0),
            ("B2", 98.0),
            ("B3", 97.0),
            ("B4", 96.0),
            ("B5", 95.0),
        ],
    );
    enter(&mut session, "A1", "5");
    assert_shows(&session, &[("B1", 5.0), ("B2", 5.0), ("B3", 6.0)]);
    put(&mut book, "C1", "=A1*2", Value::Empty);
    let document = take_over(book);
    let sheet = document.wb.sheet(0).unwrap();
    let shown = ["B1", "B2", "B3", "B4", "B5"].map(|cell| sheet.value(at(cell)));
    assert_eq!(shown, [3.0, 3.0, 4.0, 6.0, 6.0].map(number));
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
    let mut book = book(&[("A1", 1.0)], &[("B1", "=A1+1", 99.0)]);
    put(&mut book, "B3", "=A1+2", Value::Empty);
    let session = open(&book);
    assert_shows(&session, &[("B1", 2.0), ("B3", 3.0)]);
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
    assert_shows(&reopened(&session), &[("B1", 99.0), ("B2", 7.0), ("D1", 5.0)]);
}

fn assert_goes_along(formula: &str, steps: &[(&str, serde_json::Value)], cell: &str) {
    let book = book(
        &[("A1", 2.0), ("B3", 1.0), ("B4", 2.0), ("B5", 3.0)],
        &[("A3", formula, 42.0)],
    );
    let mut session = open(&book);
    run(&mut session, steps);
    assert_eq!(value(&session, cell), number(42.0), "{formula} {cell} {steps:?}");
    run(
        &mut session,
        &[typed("Z1", "3"), ("formulas.calculateNow", json!({}))],
    );
    let again = reopened(&session);
    assert_eq!(
        value(&session, cell),
        number(42.0),
        "{formula} {cell} {steps:?}, calculated"
    );
    assert_eq!(
        value(&again, cell),
        number(42.0),
        "{formula} {cell} {steps:?}, reopened"
    );
    assert_eq!(text_of(&again, cell), formula, "{cell} {steps:?}");
}

fn text_of(session: &Session, cell: &str) -> String {
    let Open::Book(session) = &session.open else {
        panic!("not a workbook");
    };
    let sheet = session.doc().unwrap().wb.sheet(0).unwrap();
    let formula = sheet.cell(at(cell)).unwrap().formula.as_ref().unwrap();
    formula.text.clone()
}

fn typed(cell: &str, input: &str) -> (&'static str, serde_json::Value) {
    ("cell.set", json!({"cell": cell, "input": input}))
}

#[test]
fn a_saved_result_goes_where_its_formula_goes() {
    let on = |range: &str| json!({"range": range});
    let undo = || ("edit.undo", json!({}));
    let to_d3 = |first: &'static str| {
        vec![
            (first, on("A3")),
            ("selection.set", on("D3")),
            ("edit.paste", json!({})),
        ]
    };
    let by_b = json!([{"column": "B", "order": "desc"}]);
    let sort = json!({"range": "A3:B5", "header": false, "keys": by_b});
    let cases = [
        (vec![("home.insertRows", on("A2"))], "A4"),
        (vec![("home.insertRows", on("A9"))], "A3"),
        (vec![("home.deleteRows", on("A2"))], "A2"),
        (vec![("home.insertColumns", on("A5"))], "B3"),
        (
            vec![("home.insertCells", json!({"range": "A3", "shift": "right"}))],
            "B3",
        ),
        (vec![("home.insertRows", on("A2")), undo()], "A3"),
        (vec![("home.deleteRows", on("A3")), undo()], "A3"),
        (vec![("edit.clearContents", on("A3")), undo()], "A3"),
        (vec![typed("A3", "7"), undo()], "A3"),
        (to_d3("edit.copy"), "A3"),
        (to_d3("edit.cut"), "D3"),
        ([to_d3("edit.cut"), vec![undo()]].concat(), "A3"),
        (vec![("data.sort", sort)], "A5"),
        (vec![("home.bold", on("A3"))], "A3"),
    ];
    for (steps, cell) in cases {
        for formula in ["MYMACRO(1)", "[1]Prices!A1", "'[1]Price list'!$A$1"] {
            assert_goes_along(formula, &steps, cell);
        }
    }
}

#[test]
fn the_same_formula_entered_again_keeps_its_result() {
    for input in ["=MYMACRO($A$1)", "=mymacro($a$1)"] {
        assert_goes_along("MYMACRO($A$1)", &[typed("A3", input)], "A3");
    }
}

#[test]
fn a_formula_whose_cells_moved_keeps_its_result() {
    let mut session = open(&book(&[("A1", 2.0)], &[("A3", "MYMACRO($A$1)", 42.0)]));
    run(&mut session, &[("home.insertRows", json!({"range": "A1"}))]);
    assert_eq!(text_of(&session, "A4"), "MYMACRO($A$2)");
    assert_shows(&session, &[("A4", 42.0)]);
    assert_shows(&reopened(&session), &[("A4", 42.0)]);
}

#[test]
fn a_formula_without_any_result_does_not_cost_the_others_theirs() {
    let mut book = book(&[], &[("A1", "MYMACRO(1)", 42.0)]);
    put(&mut book, "A2", "=[1]Prices!A1", Value::Empty);
    let document = take_over(book);
    let saved = gridcraft_engine::io::save_bytes(&document.wb, "book.xlsx").unwrap();
    let again = Session::from_bytes("book.xlsx", &saved, Limits::for_memory(0), &Locale::default()).unwrap();
    assert_shows(&again, &[("A1", 42.0)]);
    assert_eq!(value(&again, "A2"), Value::Error(CellError::Name));
}

#[test]
fn a_saved_result_follows_its_sheet() {
    for (steps, sheet) in [
        (vec![("sheet.move", json!({"sheet": 0, "to": 1}))], 1),
        (
            vec![
                ("home.deleteSheet", json!({"sheet": 1})),
                ("edit.undo", json!({})),
            ],
            0,
        ),
        (
            vec![
                ("home.deleteSheet", json!({"sheet": 0})),
                ("edit.undo", json!({})),
            ],
            0,
        ),
        (vec![("sheet.rename", json!({"sheet": 1, "name": "Renamed"}))], 0),
    ] {
        let mut book = book(&[("A1", 2.0)], &[("A3", "MYMACRO(Other!B1)", 42.0)]);
        book.sheets.push(Arc::new(Sheet::new("Other")));
        let mut session = open(&book);
        run(&mut session, &steps);
        let edit = (
            "cell.set",
            json!({"sheet": 1 - sheet, "cell": "B1", "input": "5"}),
        );
        run(&mut session, &[edit]);
        assert_eq!(value_on(&session, sheet, "A3"), number(42.0), "{steps:?}");
        assert_eq!(
            value_on(&reopened(&session), sheet, "A3"),
            number(42.0),
            "{steps:?}"
        );
    }
}

#[test]
fn a_new_formula_never_shows_the_result_of_another() {
    let name = Value::Error(CellError::Name);
    for (steps, cell) in [
        (vec![typed("D3", "=MYMACRO(A1)")], "D3"),
        (vec![typed("A3", "=MYMACRO(A2)")], "A3"),
        (vec![typed("A3", "7"), typed("A3", "=MYMACRO(A1)")], "A3"),
        (
            vec![
                ("edit.copy", json!({"range": "A3"})),
                ("selection.set", json!({"range": "A4"})),
                ("edit.paste", json!({})),
            ],
            "A4",
        ),
        (vec![("edit.fillDown", json!({"range": "A3:A4"}))], "A4"),
        (
            vec![
                ("home.insertRows", json!({"range": "A3"})),
                typed("A3", "=MYMACRO(A1)"),
            ],
            "A3",
        ),
        (
            vec![(
                "data.sort",
                json!({"range": "A3:B4", "header": false, "keys": [{"column": "B", "order": "desc"}]}),
            )],
            "A4",
        ),
        (vec![("home.deleteRows", json!({"range": "A1"}))], "A2"),
    ] {
        let book = book(
            &[("A1", 2.0), ("B3", 1.0), ("B4", 2.0)],
            &[("A3", "MYMACRO(A1)", 42.0)],
        );
        let mut session = open(&book);
        run(&mut session, &steps);
        assert_eq!(value(&session, cell), name, "{cell} {steps:?}");
    }
}

#[test]
fn a_sorted_formula_that_reads_its_own_row_keeps_its_result() {
    let book = book(
        &[("A1", 1.0), ("A2", 2.0), ("A3", 3.0)],
        &[
            ("B1", "MYMACRO(A1)", 10.0),
            ("B2", "MYMACRO(A2)", 20.0),
            ("B3", "A3*2", 6.0),
        ],
    );
    let mut session = open(&book);
    let keys = json!({"range": "A1:B3", "header": false, "keys": [{"column": "A", "order": "desc"}]});
    run(&mut session, &[("data.sort", keys)]);
    assert_shows(&session, &[("B1", 6.0), ("B2", 20.0), ("B3", 10.0)]);
}

#[test]
fn a_saved_array_moves_whole() {
    for formula in ["=MYMACRO(3)", "=[1]Prices!A1:A3"] {
        let mut book = book(&[("A1", 1.0)], &[]);
        put_array(&mut book, "C1:C3", formula, &[20.0, 40.0, 60.0]);
        let mut session = open(&book);
        run(&mut session, &[("home.insertRows", json!({"range": "A1"}))]);
        assert_shows(&session, &[("C2", 20.0), ("C3", 40.0), ("C4", 60.0)]);
        let cut = ("edit.cut", json!({"range": "C2:C4"}));
        let place = ("selection.set", json!({"range": "E5"}));
        run(&mut session, &[cut, place, ("edit.paste", json!({}))]);
        let moved = [("E5", 20.0), ("E6", 40.0), ("E7", 60.0)];
        assert_shows(&session, &moved);
        assert_shows(&reopened(&session), &moved);
    }
}

#[test]
fn a_name_that_cannot_be_calculated_leaves_the_saved_result() {
    for definition in [
        "[1]Data!$A$1",
        "Nothing*2",
        "MYMACRO(1)",
        "Inner+1",
        "Table9[Price]",
    ] {
        let mut book = book(
            &[("A1", 1.0)],
            &[("B1", "=Ext+A1", 11.0), ("B2", "=Fine+A1", 99.0)],
        );
        book.names_mut().push(named("Ext", definition));
        book.names_mut().push(named("Inner", "Inner2*2"));
        book.names_mut()
            .push(named("Inner2", "IF(Sheet1!$A$1>9,Inner,Nothing)"));
        book.names_mut().push(named("Fine", "Finer*2"));
        book.names_mut().push(named("Finer", "Sheet1!$A$1"));
        let mut session = open(&book);
        enter(&mut session, "D1", "5");
        assert_eq!(value(&session, "B1"), number(11.0), "{definition}");
        enter(&mut session, "A1", "2");
        assert_shows(&session, &[("B1", 11.0), ("B2", 6.0)]);
    }
}

#[test]
fn a_table_that_is_missing_leaves_the_saved_result() {
    let mut session = open(&book(&[("A1", 1.0)], &[("B1", "=SUM(Table9[Price])+A1", 11.0)]));
    enter(&mut session, "D1", "5");
    assert_shows(&session, &[("B1", 11.0)]);
    enter(&mut session, "A1", "2");
    assert_shows(&session, &[("B1", 11.0)]);
}

#[test]
fn a_formula_filled_down_starts_without_a_result() {
    for formula in ["MYMACRO(1)", "[1]Prices!A1"] {
        let mut session = open(&book(&[], &[("A3", formula, 42.0)]));
        run(&mut session, &[("edit.fillDown", json!({"range": "A3:A4"}))]);
        assert_shows(&session, &[("A3", 42.0)]);
        assert_eq!(value(&session, "A4"), Value::Error(CellError::Name), "{formula}");
    }
}
