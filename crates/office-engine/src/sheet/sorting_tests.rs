// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit_tests::{book, texts, tool, typed};
use super::sorting::lines_around;
use gridcraft_engine::{io, DocState, Session, Trust};
use serde_json::json;

fn lines(cells: &[(&str, &str)], change: impl FnOnce(&mut Session), held: &str) -> Option<String> {
    let mut session = typed(cells);
    change(&mut session);
    lines_around(book(&session), 0, held).map(|lines| lines.a1())
}

fn same(_: &mut Session) {}

fn merged(area: &'static str) -> impl FnOnce(&mut Session) {
    move |session| {
        session
            .execute("home.mergeCells", json!({"range": area}))
            .unwrap();
    }
}

const TITLED: [(&str, &str); 7] = [
    ("A1", "Fruit"),
    ("A2", "Kind"),
    ("B2", "Weight"),
    ("A3", "pear"),
    ("B3", "2"),
    ("A4", "apple"),
    ("B4", "1"),
];

#[test]
fn sorting_from_one_cell_leaves_title_heading_and_sums_in_place() {
    let bytes = include_bytes!("../../../../tests/documents/budget.xlsx");
    let mut session = Session::new();
    let (book, _) = io::open_bytes("budget.xlsx", bytes).unwrap();
    session.add_document(DocState::new(book, None, String::new(), Trust::Local));
    let kept = "A1 A2 B2 A8 B8 C8 A10";
    let before = texts(&session, kept);
    tool(&mut session, "B7", "sortUp", "B");
    let names = |session: &Session| texts(session, "A3 A4 A5 A6 A7").join(" ");
    assert_eq!(names(&session), "Garden Travel Power Food Rent");
    tool(&mut session, "A4", "sortUp", "A");
    assert_eq!(names(&session), "Food Garden Power Rent Travel");
    assert_eq!(texts(&session, kept), before);
}

#[test]
fn sorting_a_plain_list_moves_every_line() {
    let list = [
        ("A1", "milk"),
        ("A2", "bread"),
        ("A3", "eggs"),
        ("B3", "12"),
        ("A4", "apples"),
    ];
    let mut session = typed(&list);
    tool(&mut session, "A2", "sortUp", "A");
    assert_eq!(
        texts(&session, "A1 A2 A3 A4 B3 B4"),
        ["apples", "bread", "eggs", "milk", "12", ""]
    );
}

#[test]
fn a_title_reaches_across_columns() {
    assert_eq!(lines(&TITLED, same, "B3").as_deref(), Some("A1:B4"));
    assert_eq!(lines(&TITLED, merged("A1:B1"), "A4").as_deref(), Some("A2:B4"));
    assert_eq!(lines(&TITLED, merged("A1:A2"), "B4").as_deref(), Some("A1:B4"));
    let bold = |session: &mut Session| tool(session, "A1", "bold", "");
    assert_eq!(lines(&TITLED, bold, "B3").as_deref(), Some("A1:B4"));
}

#[test]
fn only_a_formula_over_the_lines_above_it_is_a_sum() {
    let numbers = [("A1", "3"), ("A2", "2"), ("A3", "1"), ("B1", "1"), ("B2", "1")];
    for (formula, expected) in [
        ("=SUM(B1:B2)", "A1:B2"),
        ("=SUM(sheet1!B1:B2)", "A1:B2"),
        ("=SUM(Other!B1:B2)", "A1:B3"),
        ("=SUM(A1:A2)", "A1:B3"),
        ("=B2*2", "A1:B3"),
        ("=MAX(B1:B2)+1", "A1:B3"),
        ("=IF(A3=\"\",0,MAX(B1:B2)+1)", "A1:B3"),
        ("=VLOOKUP(1,B1:B2,1)", "A1:B3"),
        ("=SUM(B4:B9)", "A1:B3"),
    ] {
        let cells = [&numbers[..], &[("B3", formula)]].concat();
        assert_eq!(lines(&cells, same, "A2").as_deref(), Some(expected), "{formula}");
    }
}

#[test]
fn everything_from_the_first_sum_on_stays() {
    let cells = [
        ("A1", "3"),
        ("A2", "2"),
        ("A3", "1"),
        ("A4", "=SUM(A1:A3)"),
        ("A5", "=A4*0.2"),
        ("A6", "=A4+A5"),
    ];
    let mut session = typed(&cells);
    tool(&mut session, "A2", "sortUp", "A");
    assert_eq!(
        texts(&session, "A1 A2 A3 A4 A5 A6"),
        ["1", "2", "3", "6", "1.2", "7.2"]
    );
    assert_eq!(lines(&cells, same, "A4").as_deref(), Some("A1:A3"));
    assert!(lines(&cells, same, "A5").is_none());
}

#[test]
fn chosen_cells_and_tables_are_left_to_the_engine_and_one_line_stays() {
    assert!(lines(&TITLED, same, "A1:B4").is_none());
    let table = |session: &mut Session| {
        session
            .execute("insert.table", json!({"range": "A2:B4", "header": true}))
            .unwrap();
    };
    assert!(lines(&TITLED, table, "B3").is_none());
    let sums = [("A1", "1"), ("A2", "=SUM(B1:B2)"), ("A3", "=SUM(A1:A2)")];
    assert_eq!(lines(&sums, same, "A1").as_deref(), Some("A1:A2"));
    let one_line = [
        ("A1", "Fruit"),
        ("A2", "pear"),
        ("B2", "2"),
        ("B3", "=SUM(B1:B2)"),
    ];
    assert_eq!(lines(&one_line, merged("A1:B1"), "A2").as_deref(), Some("A2:B2"));
}
