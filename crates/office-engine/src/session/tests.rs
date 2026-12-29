// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use crate::region::tests::{finnish, hungarian, known, swedish};
use gridcraft_engine::core::CellRef;
use gridcraft_engine::core::Value;
use gridcraft_engine::display::{cell_text, edit_text};
use gridcraft_engine::model::{Cell, NumFmt, Workbook};

const CELLS: [(f64, &str); 18] = [
    (45999.0, "m/d/yyyy"),
    (46000.0, "yyyy-mm-dd"),
    (46000.0, "dd.mm.yyyy"),
    (46000.0, "d-mmm-yy"),
    (46000.0, "[$-F800]dddd, mmmm dd, yyyy"),
    (46000.75, "m/d/yyyy h:mm"),
    (46000.760416666664, "dd/mm/yyyy hh:mm"),
    (0.75, "h:mm"),
    (0.7604282407407408, "h:mm:ss AM/PM"),
    (1.5, "[h]:mm:ss"),
    (0.0725, "0.00%"),
    (1234.5, "General"),
    (-1234.5, "General"),
    (-0.001, "0.000"),
    (1234567.25, "#,##0.00"),
    (-1234567.0, "#,##0"),
    (1234.5, "#,##0.00 [$€-407]"),
    (-99.5, "\"$\"#,##0.00"),
];

fn locales() -> [Locale; 6] {
    [
        known("en_US"),
        known("de_DE"),
        finnish(),
        swedish(),
        hungarian(),
        known("ja_JP"),
    ]
}

fn at(row: usize) -> CellRef {
    CellRef::new(row as u32, 0)
}

fn file(cells: &[(Value, &str)]) -> Vec<u8> {
    let mut book = Workbook::new();
    for (row, (value, code)) in cells.iter().enumerate() {
        let style = book
            .styles
            .derive(Default::default(), |style| style.num_fmt = NumFmt::new(code));
        let cell = Cell {
            value: value.clone(),
            style,
            ..Cell::default()
        };
        book.sheet_mut(0).unwrap().set_cell(at(row), cell);
    }
    gridcraft_engine::io::save_bytes(&book, "book.xlsx").unwrap()
}

fn numbers() -> Vec<u8> {
    let cells: Vec<(Value, &str)> = CELLS
        .iter()
        .map(|&(number, code)| (Value::Number(number), code))
        .collect();
    file(&cells)
}

fn open(bytes: &[u8], locale: &Locale) -> Session {
    Session::from_bytes("book.xlsx", bytes, Limits::for_memory(0), locale).unwrap()
}

fn book(session: &Session) -> &Workbook {
    match &session.open {
        Open::Book(session) => &session.doc().unwrap().wb,
        Open::Text(_) | Open::Slides(_) => panic!("not a workbook"),
    }
}

fn stored(session: &Session, row: usize) -> (Value, String) {
    let book = book(session);
    let sheet = book.sheet(0).unwrap();
    let code = book.styles.get(sheet.style_id(at(row))).num_fmt.as_str();
    (sheet.value(at(row)), code.to_owned())
}

fn shown(session: &Session, row: usize) -> String {
    let book = book(session);
    cell_text(book, book.sheet(0).unwrap(), at(row))
}

fn offered(session: &Session, row: usize) -> String {
    let book = book(session);
    edit_text(book, book.sheet(0).unwrap(), at(row))
}

fn enter(session: &mut Session, row: usize, input: &str) {
    let change = Change::Cell {
        page: 0,
        cell: at(row).a1(),
        input: input.to_owned(),
    };
    session.step(1, &change).unwrap();
}

#[test]
fn a_file_opens_in_the_phones_formats() {
    let bytes = numbers();
    let expected = [
        ("12/8/2025", "1,234,567.25"),
        ("08.12.2025", "1.234.567,25"),
        ("8.12.2025", "1\u{a0}234\u{a0}567,25"),
        ("2025-12-08", "1\u{a0}234\u{a0}567,25"),
        ("2025. 12. 08.", "1\u{a0}234\u{a0}567,25"),
        ("2025/12/8", "1,234,567.25"),
    ];
    for (locale, (date, number)) in locales().iter().zip(expected) {
        let session = open(&bytes, locale);
        assert_eq!(
            (shown(&session, 0).as_str(), shown(&session, 14).as_str()),
            (date, number)
        );
    }
}

#[test]
fn confirming_a_cell_unchanged_changes_nothing() {
    let bytes = numbers();
    for locale in locales() {
        let mut session = open(&bytes, &locale);
        for (row, (number, code)) in CELLS.into_iter().enumerate() {
            let before = stored(&session, row);
            assert_eq!(before.1, code);
            let text = offered(&session, row);
            enter(&mut session, row, &text);
            let (value, format) = stored(&session, row);
            let close = matches!(value, Value::Number(now) if (now - number).abs() < 1e-9);
            assert!(close, "{} {code}: {text:?} became {value:?}", locale.tag);
            assert_eq!(format, code, "{}: {text:?}", locale.tag);
        }
    }
}

#[test]
fn input_is_read_the_way_the_phone_writes_it() {
    let blank = file(&[]);
    let date = "m/d/yyyy";
    let cases = [
        (known("en_US"), "12/9/2025", 46000.0, date),
        (known("de_DE"), "9.12.2025", 46000.0, date),
        (known("de_DE"), "1.234,5", 1234.5, "#,##0.00"),
        (known("ja_JP"), "2025/12/9", 46000.0, date),
        (finnish(), "9.12.2025", 46000.0, date),
        (finnish(), "9.12.2025 18:00", 46000.75, "m/d/yyyy h:mm"),
        (finnish(), "9. joulukuuta 2025", 46000.0, "d-mmm-yy"),
        (finnish(), "1 234,5", 1234.5, "#,##0.00"),
        (finnish(), "-0,5", -0.5, "General"),
        (finnish(), "7,25 %", 0.0725, "0.00%"),
        (finnish(), "18:00", 0.75, "h:mm"),
        (finnish(), "3,50 €", 3.5, "General"),
        (swedish(), "2025-12-09", 46000.0, "yyyy-mm-dd"),
        (hungarian(), "2025.12.09", 46000.0, date),
        (hungarian(), "2025. 12. 09.", 46000.0, date),
        (hungarian(), "2025. 12. 09. 18:00", 46000.75, "m/d/yyyy h:mm"),
    ];
    for (locale, input, number, code) in cases {
        let mut session = open(&blank, &locale);
        enter(&mut session, 0, input);
        assert_eq!(
            stored(&session, 0),
            (Value::Number(number), code.to_owned()),
            "{} {input}",
            locale.tag
        );
    }
}

#[test]
fn text_and_formulas_are_taken_as_typed() {
    let cells = [(Value::text("old"), "@"), (Value::Number(1.0), "General")];
    let mut session = open(&file(&cells), &finnish());
    for input in ["1,5", "9.12.2025", "2025. 12. 09."] {
        enter(&mut session, 0, input);
        assert_eq!(stored(&session, 0), (Value::text(input), "@".to_owned()));
    }
    enter(&mut session, 1, "=ROUND(1.26,1)+SUM(1,2)");
    assert_eq!(stored(&session, 1).0, Value::Number(4.3));
    assert_eq!(offered(&session, 1), "=ROUND(1.26,1)+SUM(1,2)");
    enter(&mut session, 1, "1.234.5");
    assert_eq!(stored(&session, 1).0, Value::text("1.234.5"));
}

#[test]
fn the_phones_formats_never_reach_the_file() {
    let cells: Vec<(Value, &str)> = CELLS
        .iter()
        .map(|&(number, code)| (Value::Number(number), code))
        .chain([(Value::text("9.12.2025"), "General")])
        .collect();
    let bytes = file(&cells);
    let american = open(&bytes, &known("en_US")).open.to_bytes().unwrap();
    for locale in locales() {
        let mut session = open(&bytes, &locale);
        assert!(session.open.to_bytes().unwrap() == american, "{}", locale.tag);
        for row in 0..cells.len() {
            let text = offered(&session, row);
            enter(&mut session, row, &text);
        }
        assert!(
            session.open.to_bytes().unwrap() == american,
            "{} confirmed",
            locale.tag
        );
    }
}

#[test]
fn letters_typed_and_undone_leave_a_letter_as_it_was_saved() {
    let bytes = include_bytes!("../../../../tests/documents/letter.docx");
    let limits = Limits::for_memory(0);
    let mut session = Session::from_bytes("letter.docx", bytes, limits, &Locale::default()).unwrap();
    assert!(!session.view().unwrap().unsaved);
    let Open::Text(letter) = &mut session.open else {
        panic!("a letter is text");
    };
    letter.run_ime("text.insert", &json!({"text": "x"})).unwrap();
    assert!(session.view().unwrap().unsaved);
    session.step(1, &Change::Undo).unwrap();
    assert!(!session.view().unwrap().unsaved);
    session.step(2, &Change::Redo).unwrap();
    assert!(session.view().unwrap().unsaved);
}

#[test]
fn every_failure_has_the_name_the_page_asks_for() {
    let page = include_str!("../../../../qml/pages/DocumentPage.qml");
    for failure in [
        Failure::Unknown,
        Failure::Unreadable,
        Failure::TooLarge,
        Failure::Locked,
    ] {
        assert!(
            page.contains(&format!("case \"{}\":", failure.name())),
            "{failure:?}"
        );
    }
    assert_eq!(
        (Failure::Damaged.name(), Failure::Refused.name()),
        ("damaged", "refused")
    );
}
