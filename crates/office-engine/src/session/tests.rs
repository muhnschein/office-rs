// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use crate::region::tests::{finnish, hungarian, known, swedish};
use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::display::cell_text;
use gridcraft_engine::model::{Cell, Formula, NumFmt, StyleId, Workbook};
use office_core::numbers::real;

const CELLS: [(f64, &str); 18] = [
    (45999.0, "m/d/yyyy"),
    (46000.0, "yyyy-mm-dd"),
    (46000.0, "dd.mm.yyyy"),
    (46000.0, "d-mmm-yy"),
    (46000.0, "[$-F800]dddd, mmmm dd, yyyy"),
    (46000.75, "m/d/yyyy h:mm"),
    (46_000.760_416_666_664, "dd/mm/yyyy hh:mm"),
    (0.75, "h:mm"),
    (0.760_428_240_740_740_8, "h:mm:ss AM/PM"),
    (1.5, "[h]:mm:ss"),
    (0.0725, "0.00%"),
    (1234.5, "General"),
    (-1234.5, "General"),
    (-0.001, "0.000"),
    (1_234_567.25, "#,##0.00"),
    (-1_234_567.0, "#,##0"),
    (1234.5, "#,##0.00 [$€-407]"),
    (-99.5, "\"$\"#,##0.00"),
];

const TEXTS: [&str; 22] = [
    "1.2.3.",
    "10.11.12.",
    "1,5",
    "1.5",
    "1.2.2025",
    "9.12.2025.",
    "9.12.2025. foo",
    "2025. 12. 09.",
    "2025.12.09. 18:00",
    "12.30.45.",
    "5.4.",
    "12.30",
    "12:30",
    "1 000",
    "1.000",
    "50 %",
    "TRUE",
    "#N/A",
    "=A1",
    "'quoted",
    "+5+4",
    "9. joulukuuta 2025",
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
    CellRef::new(u32::try_from(row).unwrap(), 0)
}

fn file(cells: &[(Value, &str)]) -> Vec<u8> {
    let mut book = Workbook::new();
    for (row, (value, code)) in cells.iter().enumerate() {
        let style = book
            .styles
            .derive(StyleId::default(), |style| style.num_fmt = NumFmt::new(code));
        let cell = Cell {
            value: value.clone(),
            style,
            ..Cell::default()
        };
        book.sheet_mut(0).unwrap().set_cell(at(row), cell);
    }
    gridcraft_engine::io::save_bytes(&book, "book.xlsx").unwrap()
}

fn cells() -> Vec<(Value, &'static str)> {
    let numbers = CELLS.map(|(number, code)| (Value::Number(number), code));
    let texts = TEXTS.map(|text| (Value::text(text), "General"));
    numbers.into_iter().chain(texts).collect()
}

fn numbers() -> Vec<u8> {
    file(&CELLS.map(|(number, code)| (Value::Number(number), code)))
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
    crate::region::offered(book, book.sheet(0).unwrap(), at(row))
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

fn same(one: &Value, other: &Value) -> bool {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => (one - other).abs() < 1e-9,
        _ => one == other,
    }
}

#[test]
fn confirming_a_cell_unchanged_changes_nothing() {
    let cells = cells();
    let bytes = file(&cells);
    for locale in locales() {
        let mut session = open(&bytes, &locale);
        for (row, (value, code)) in cells.iter().enumerate() {
            let text = offered(&session, row);
            enter(&mut session, row, &text);
            let expected = (value.clone(), (*code).to_owned());
            assert_eq!(stored(&session, row), expected, "{}: {text:?}", locale.tag);
        }
    }
}

#[test]
fn what_a_cell_offers_means_the_same_in_another_cell() {
    let cells = cells();
    let others: Vec<(Value, &str)> = cells
        .iter()
        .map(|(_, code)| (Value::Number(7.0), *code))
        .collect();
    let (bytes, others) = (file(&cells), file(&others));
    for locale in locales() {
        let session = open(&bytes, &locale);
        let mut other = open(&others, &locale);
        for (row, (value, code)) in cells.iter().enumerate() {
            let text = offered(&session, row);
            enter(&mut other, row, &text);
            let (taken, format) = stored(&other, row);
            assert!(
                same(&taken, value),
                "{} {code}: {text:?} became {taken:?}",
                locale.tag
            );
            assert_eq!(format, *code, "{}: {text:?}", locale.tag);
        }
    }
}

#[test]
fn a_page_offers_text_that_looks_like_a_date_as_text() {
    let bytes = file(&[(Value::text("2025. 12. 09."), "General")]);
    let mut session = open(&bytes, &hungarian());
    let place = session.view().unwrap().place(0, (1.0, 1.0), (1.0, 1.0)).unwrap();
    assert_eq!(
        (place.text.as_str(), place.input.as_str()),
        ("2025. 12. 09.", "'2025. 12. 09.")
    );
}

#[test]
fn confirming_an_array_keeps_it_an_array() {
    let mut book = Workbook::new();
    let mut formula = Formula::new("=SEQUENCE(3)*2");
    formula.array = RangeRef::parse("A1:A3");
    let sheet = book.sheet_mut(0).unwrap();
    sheet.set_cell(at(0), Cell::formula(formula));
    let bytes = gridcraft_engine::io::save_bytes(&book, "book.xlsx").unwrap();
    let mut session = open(&bytes, &finnish());
    let before = session.written(&[]).unwrap().bytes;
    for row in 0..3 {
        assert_eq!(stored(&session, row).0, Value::Number(2.0 * real(row + 1)));
        let text = offered(&session, row);
        enter(&mut session, row, &text);
    }
    assert!(session.written(&[]).unwrap().bytes == before);
}

#[test]
fn only_a_whole_date_may_end_with_a_dot() {
    let blank = file(&[]);
    for locale in [known("de_DE"), finnish(), hungarian()] {
        for text in [
            "1.2.3.",
            "10.11.12.",
            "12.30.45.",
            "2025. 13. 45.",
            "2025. 12. 09. foo",
            "2025.12.1.5",
            "2025.1.2.0 18:00",
        ] {
            let mut session = open(&blank, &locale);
            enter(&mut session, 0, text);
            assert_eq!(stored(&session, 0).0, Value::text(text), "{}", locale.tag);
        }
    }
    let mut session = open(&blank, &known("de_DE"));
    enter(&mut session, 0, "9.12.2025.");
    assert_eq!(stored(&session, 0).0, Value::text("9.12.2025."));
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
    let american = open(&bytes, &known("en_US")).written(&[]).unwrap().bytes;
    for locale in locales() {
        let mut session = open(&bytes, &locale);
        assert!(session.written(&[]).unwrap().bytes == american, "{}", locale.tag);
        for row in 0..cells.len() {
            let text = offered(&session, row);
            enter(&mut session, row, &text);
        }
        assert!(
            session.written(&[]).unwrap().bytes == american,
            "{} confirmed",
            locale.tag
        );
    }
}

#[test]
fn the_engines_words_give_the_reason() {
    for (told, reason) in [
        ("this workbook is password-protected", Failure::Locked),
        (
            "the workbook uses XOR obfuscation encryption, which is not read",
            Failure::Locked,
        ),
        (
            "Excel 5.0/95 workbooks (BIFF5) are not supported",
            Failure::TooOld,
        ),
        (
            "the presentation was made by PowerPoint 95 or earlier",
            Failure::TooOld,
        ),
        ("not a Word file: magic 0xA5DB, expected 0xA5EC", Failure::TooOld),
        ("the file is too large: XLS", Failure::TooLarge),
        (
            "the parts decompress to more than 512 MiB in all",
            Failure::TooLarge,
        ),
        ("part a decompresses to more than 512 MiB", Failure::TooLarge),
        ("stream \"Pictures\" is larger than the file", Failure::Damaged),
        (
            "limit exceeded: the file holds more than 9 parts",
            Failure::TooLarge,
        ),
        (
            "limit exceeded: XML elements are nested deeper than 257 levels",
            Failure::Damaged,
        ),
        ("password.doc: no document", Failure::Damaged),
    ] {
        assert_eq!(Failure::from_engine("password.doc", told), reason, "{told}");
    }
}

#[test]
fn every_failure_has_the_name_the_page_asks_for() {
    let page = include_str!("../../../../qml/pages/DocumentPage.qml");
    for failure in [
        Failure::Unknown,
        Failure::Missing,
        Failure::CardOut,
        Failure::Unreadable,
        Failure::TooLarge,
        Failure::Locked,
        Failure::NotYet,
        Failure::Empty,
        Failure::TooOld,
    ] {
        let case = format!("case \"{}\":", failure.name());
        assert_eq!(page.matches(&case).count(), 2, "text and hint for {failure:?}");
    }
    assert_eq!(
        (Failure::Damaged.name(), Failure::Refused.name()),
        ("damaged", "refused")
    );
}

#[test]
fn pictures_stay_decoded_after_a_change() {
    let mut session = open(&file(&[]), &Locale::default());
    let before = session.view().unwrap().content.decoded().unwrap();
    enter(&mut session, 0, "1");
    let after = session.view().unwrap().content.decoded().unwrap();
    assert!(Arc::ptr_eq(&before, &after));
}

#[test]
fn photos_in_a_sheet_share_the_limit_of_those_in_slides() {
    let bytes = include_bytes!("../../../../tests/documents/budget.xlsx");
    let session =
        Session::from_bytes("budget.xlsx", bytes, Limits::for_memory(0), &Locale::default()).unwrap();
    assert!(matches!(session.pictures.as_deref(), Some(Pictures::InSlides)));
}

#[test]
fn a_recalculation_can_stop_and_a_cell_nobody_reads_needs_none() {
    let bytes = include_bytes!("../../../../tests/documents/budget.xlsx");
    let limits = Limits::for_memory(0);
    let mut session = Session::from_bytes("budget.xlsx", bytes, limits, &Locale::default()).unwrap();
    let mut points = |cell: &str| {
        let change = Change::Cell {
            page: 1,
            cell: cell.to_owned(),
            input: "7".to_owned(),
        };
        stop::testing::points(|| session.step(1, &change).unwrap())
    };
    assert_eq!(points("H40"), 0);
    assert!(points("A2") > 0);
}

#[test]
fn only_the_last_copy_is_kept_and_without_exports() {
    let bytes = include_bytes!("../../../../tests/documents/letter.docx");
    let Ok((Open::Text(mut session), _)) =
        Open::from_bytes("letter.docx", Format::Docx, bytes, &Locale::default())
    else {
        panic!("a letter opens as text");
    };
    let start = session.sel.focus.clone();
    let mut writer = Writer::default();
    for letters in [2, 1] {
        let mut end = start.clone();
        end.off = letters;
        session.set_selection(wordcraft_engine::Selection {
            anchor: start.clone(),
            focus: end,
        });
        writer.step(&mut session, &TextStep::Copy(String::new())).unwrap();
    }
    assert_eq!(session.clipboard_text, "T");
    assert!(session.clip_history.is_empty());
    assert_eq!(session.clipboard_html.len() + session.clipboard_rtf.len(), 0);
}

#[test]
fn letters_typed_and_undone_leave_a_letter_as_it_was_saved() {
    let bytes = include_bytes!("../../../../tests/documents/letter.docx");
    let mut session =
        Session::from_bytes("letter.docx", bytes, Limits::for_memory(0), &Locale::default()).unwrap();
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
fn an_open_sheet_keeps_no_second_copy_of_its_file() {
    let bytes = include_bytes!("../../../../tests/documents/budget.xlsx");
    let Ok((Open::Book(book), _)) = Open::from_bytes("budget.xlsx", Format::Xlsx, bytes, &Locale::default())
    else {
        panic!("a budget is a book");
    };
    assert_eq!(book.journal.len(), 0);
}
