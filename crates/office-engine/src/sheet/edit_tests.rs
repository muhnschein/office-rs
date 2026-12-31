// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit::{copied, formula_problem, functions, set_cell, use_tool};
use super::sketch::Scratch;
use super::BookView;
use crate::region::tests::{finnish, known};
use crate::region::{offered, Locale};
use crate::session::{view_of, Change, Refusal};
use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::model::{
    BorderStyle, CalcMode, Cell, Color, EditRange, Formula, NumFmt, PasswordHash, Sheet, SheetProtection,
    Style, StyleId, Visibility, Workbook,
};
use gridcraft_engine::{display, io, DocState, Session, Trust};
use office_core::Limits;
use serde_json::json;
use std::sync::Arc;

const OWN_THREAD_STACK: usize = 8 * 1024 * 1024;

pub fn session(fill: impl FnOnce(&mut Workbook)) -> Session {
    let mut book = Workbook::new();
    fill(&mut book);
    let mut session = Session::new();
    session.add_document(DocState::new(book, None, String::new(), Trust::Local));
    session
}

pub fn typed(cells: &[(&str, &str)]) -> Session {
    let mut session = session(|_| {});
    for (cell, input) in cells {
        set_cell(&mut session, 0, cell, input).unwrap();
    }
    session
}

pub fn book(session: &Session) -> &Arc<Workbook> {
    &session.doc().unwrap().wb
}

pub fn text(book: &Workbook, page: usize, cell: &str) -> String {
    let sheet = book.sheet(page).unwrap();
    display::cell_text(book, sheet, CellRef::parse(cell).unwrap())
}

pub fn texts(session: &Session, cells: &str) -> Vec<String> {
    let of = |cell| text(book(session), 0, cell);
    cells.split(' ').map(of).collect()
}

fn style(session: &Session, cell: &str) -> Style {
    let book = book(session);
    let id = book.sheet(0).unwrap().style_id(CellRef::parse(cell).unwrap());
    book.styles.get(id).clone()
}

pub fn tool(session: &mut Session, area: &str, tool: &str, value: &str) {
    use_tool(session, 0, area, tool, value).unwrap();
}

fn three_sheets(book: &mut Workbook) {
    let mut hidden = Sheet::new("Hidden");
    hidden.visibility = Visibility::Hidden;
    book.sheets.push(Arc::new(hidden));
    book.sheets.push(Arc::new(Sheet::new("Last")));
}

fn protect(book: &mut Workbook) {
    let open = book
        .styles
        .derive(StyleId::default(), |style| style.protection.locked = false);
    let range = |title: &str, area: &str| EditRange {
        title: title.to_owned(),
        ranges: vec![RangeRef::parse(area).unwrap()],
        password: None,
        security_descriptor: None,
    };
    let sheet = book.sheet_mut(0).unwrap();
    sheet.set_style(CellRef::parse("B1").unwrap(), open);
    sheet.edit_ranges = vec![
        range("Open", "C1:C2"),
        range("Named users", "D1"),
        range("Secret", "E1"),
    ];
    sheet.edit_ranges[1].security_descriptor = Some("O:WDG:WD".to_owned());
    sheet.edit_ranges[2].password = Some(PasswordHash::new_for_files("secret", b"salt"));
    sheet.protection = Some(SheetProtection::default());
}

#[test]
fn typing_goes_to_the_page_that_shows() {
    let mut session = session(three_sheets);
    set_cell(&mut session, 1, "B2", "=1+2").unwrap();
    assert_eq!(text(book(&session), 2, "B2"), "3");
    assert_eq!(text(book(&session), 1, "B2"), "");
    set_cell(&mut session, 1, "B2", "").unwrap();
    assert_eq!(text(book(&session), 2, "B2"), "");
    assert!(set_cell(&mut session, 2, "A1", "1").is_err());
}

#[test]
fn a_decimal_comma_makes_a_number_where_the_phone_writes_one() {
    let mut session = session(|_| {});
    session.set_system_region(known("de_DE").region());
    tool(&mut session, "B1", "number", "@");
    for cell in ["A1", "B1"] {
        set_cell(&mut session, 0, cell, "3,5").unwrap();
    }
    set_cell(&mut session, 0, "A2", "=A1*2").unwrap();
    set_cell(&mut session, 0, "A3", "1.234,5").unwrap();
    set_cell(&mut session, 0, "A4", "5.12.2026").unwrap();
    assert_eq!(
        texts(&session, "A1 A2 A3 A4 B1"),
        ["3,5", "7", "1.234,50", "05.12.2026", "3,5"]
    );
    let sheet = book(&session).sheet(0).unwrap();
    assert!(sheet.value(CellRef::new(0, 0)).is_number());
    assert!(sheet.value(CellRef::new(0, 1)).is_text());
}

#[test]
fn text_from_another_app_is_read_in_the_phones_region() {
    let mut session = session(|_| {});
    session.set_system_region(finnish().region());
    use_tool(
        &mut session,
        0,
        "A1",
        "paste",
        "1,5\tkaksi, kolme\r\n5.12.2026\t=A1*2\n",
    )
    .unwrap();
    assert_eq!(
        texts(&session, "A1 B1 A2 B2"),
        ["1,5", "kaksi, kolme", "5.12.2026", "3"]
    );
    assert_eq!(texts(&session, "A3"), [""]);
}

#[test]
fn copied_cells_are_pasted_on_the_page_that_shows() {
    let mut session = session(three_sheets);
    set_cell(&mut session, 0, "A1", "7").unwrap();
    set_cell(&mut session, 0, "B1", "=A1+1").unwrap();
    tool(&mut session, "A1:B1", "copy", "");
    use_tool(&mut session, 1, "B3", "paste", "").unwrap();
    let after = book(&session);
    assert_eq!(
        (text(after, 2, "B3"), text(after, 2, "C3")),
        ("7".to_owned(), "8".to_owned())
    );
    assert_eq!(text(after, 0, "B3"), "");
    assert_eq!(after.active_sheet(), 0);
    session.execute("edit.undo", json!({})).unwrap();
    assert_eq!(book(&session).active_sheet(), 0);
}

#[test]
fn a_copied_cell_fills_the_area_it_is_pasted_on() {
    let mut session = typed(&[("A1", "7")]);
    tool(&mut session, "A1", "copy", "");
    tool(&mut session, "B2:C3", "paste", "7");
    assert_eq!(texts(&session, "B2 C2 B3 C3 D2"), ["7", "7", "7", "7", ""]);
}

#[test]
fn text_from_another_app_is_pasted_cell_by_cell() {
    let mut session = typed(&[("A1", "7")]);
    tool(&mut session, "A1", "copy", "");
    tool(&mut session, "B2", "paste", "one\t2\nthree\t4");
    assert_eq!(texts(&session, "B2 C2 B3 C3"), ["one", "2", "three", "4"]);
}

#[test]
fn cut_cells_move_and_formulas_follow_them() {
    let mut session = typed(&[("A1", "7"), ("B1", "=A1")]);
    tool(&mut session, "A1", "cut", "");
    assert_eq!(texts(&session, "A1"), ["7"]);
    tool(&mut session, "A3", "paste", "");
    assert_eq!(texts(&session, "A1 A3 B1"), ["", "7", "7"]);
}

#[test]
fn filling_repeats_the_first_line_of_the_area() {
    let mut session = typed(&[("A1", "1"), ("A2", "2"), ("A3", "3"), ("B1", "=A1*10")]);
    tool(&mut session, "B1:B3", "fillDown", "");
    assert_eq!(texts(&session, "B1 B2 B3 B4"), ["10", "20", "30", ""]);
    tool(&mut session, "B3:C3", "fillRight", "");
    assert_eq!(texts(&session, "C3 C2"), ["300", ""]);
}

#[test]
fn clearing_takes_the_contents_and_leaves_the_look() {
    let mut session = typed(&[("A1", "1"), ("A2", "2")]);
    tool(&mut session, "A1", "bold", "");
    tool(&mut session, "A1", "clear", "");
    assert_eq!(texts(&session, "A1 A2"), ["", "2"]);
    assert!(style(&session, "A1").font.bold);
}

#[test]
fn looks_change_in_the_area_only() {
    let mut session = typed(&[("B2", "0.5"), ("C2", "0.5")]);
    tool(&mut session, "B2", "colour", "#FF0000");
    tool(&mut session, "B2", "number", "0.00%");
    tool(&mut session, "B2", "border", "outside");
    let (changed, other) = (style(&session, "B2"), style(&session, "C2"));
    assert_eq!(changed.fill.fg, Color::rgb(255, 0, 0));
    assert_eq!(texts(&session, "B2 C2"), ["50.00%", "0.5"]);
    assert_eq!(changed.borders.top.style, BorderStyle::Thin);
    assert_eq!(other, Style::default());
}

#[test]
fn bold_turns_over_what_the_area_starts_with() {
    let mut session = typed(&[("A1", "1"), ("B2", "2")]);
    tool(&mut session, "A1", "bold", "");
    tool(&mut session, "B2:B3", "bold", "");
    let bold = |session: &Session| ["A1", "B2", "B3"].map(|cell| style(session, cell).font.bold);
    assert_eq!(bold(&session), [true, true, true]);
    tool(&mut session, "B2:B3", "bold", "");
    assert_eq!(bold(&session), [true, false, false]);
}

#[test]
fn whole_rows_and_columns_come_and_go_with_the_area() {
    let mut session = typed(&[("A3", "above"), ("A4", "below"), ("D9", "=A4")]);
    tool(&mut session, "B4:D8", "insertRows", "");
    assert_eq!(
        texts(&session, "A3 A4 A8 A9 D14"),
        ["above", "", "", "below", "below"]
    );
    tool(&mut session, "B4:D8", "deleteRows", "");
    assert_eq!(texts(&session, "A3 A4 D9"), ["above", "below", "below"]);
    tool(&mut session, "A2:B7", "insertColumns", "");
    assert_eq!(texts(&session, "A4 B4 C4 F9"), ["", "", "below", "below"]);
    tool(&mut session, "A2:B7", "deleteColumns", "");
    assert_eq!(texts(&session, "A4 D9"), ["below", "below"]);
}

#[test]
fn rows_added_below_are_as_many_as_the_area_has() {
    let mut session = typed(&[("A4", "in"), ("A8", "last"), ("A9", "below")]);
    tool(&mut session, "B4:D8", "insertRowsBelow", "");
    assert_eq!(
        texts(&session, "A4 A8 A9 A13 A14"),
        ["in", "last", "", "", "below"]
    );
    session.execute("edit.undo", json!({})).unwrap();
    assert_eq!(texts(&session, "A8 A9"), ["last", "below"]);
}

#[test]
fn rows_added_below_a_merged_cell_leave_it_whole() {
    let mut session = session(|book| {
        let sheet = book.sheet_mut(0).unwrap();
        sheet.merges.push(RangeRef::parse("B2:B4").unwrap());
    });
    set_cell(&mut session, 0, "A5", "below").unwrap();
    tool(&mut session, "B2", "insertRowsBelow", "");
    assert_eq!(texts(&session, "A5 A7 A8"), ["", "", "below"]);
    let merges = &book(&session).sheet(0).unwrap().merges;
    assert_eq!(merges.as_slice(), [RangeRef::parse("B2:B4").unwrap()]);
}

#[test]
fn rows_below_the_last_one_are_refused() {
    let mut session = typed(&[("A1", "1"), ("A1048575", "end")]);
    let before = Arc::clone(book(&session));
    for area in ["A1048576", "A1048575:A1048576", "A1048574:A1048575", "A1"] {
        assert!(
            use_tool(&mut session, 0, area, "insertRowsBelow", "").is_err() == (area != "A1"),
            "{area}"
        );
        assert_eq!(Arc::ptr_eq(book(&session), &before), area != "A1", "{area}");
    }
    assert!(use_tool(&mut session, 0, "nowhere", "insertRowsBelow", "").is_err());
}

#[test]
fn a_width_goes_to_every_column_of_the_area() {
    let mut session = typed(&[("B2", "1")]);
    let widths = |session: &Session| {
        let sheet = book(session).sheet(0).unwrap();
        [0, 1, 2, 3].map(|column| sheet.col_width(column))
    };
    let before = widths(&session);
    tool(&mut session, "B2:C3", "columnWidth", "20");
    assert_eq!(
        widths(&session).map(f32::to_bits),
        [before[0], 145.0, 145.0, before[3]].map(f32::to_bits)
    );
    session.execute("edit.undo", json!({})).unwrap();
    assert_eq!(widths(&session).map(f32::to_bits), before.map(f32::to_bits));
    for wrong in ["", "wide", "256", "-1", "NaN"] {
        let refused = use_tool(&mut session, 0, "B2", "columnWidth", wrong);
        assert!(refused.is_err(), "{wrong}");
    }
    assert_eq!(widths(&session).map(f32::to_bits), before.map(f32::to_bits));
}

#[test]
fn sorting_moves_whole_lines_of_the_area() {
    let cells = [
        ("A1", "2"),
        ("A2", "3"),
        ("A3", "1"),
        ("B1", "x"),
        ("B2", "z"),
        ("B3", "y"),
    ];
    let mut session = typed(&cells);
    tool(&mut session, "A1:B3", "sortUp", "B");
    assert_eq!(
        texts(&session, "A1 A2 A3 B1 B2 B3"),
        ["2", "1", "3", "x", "y", "z"]
    );
    tool(&mut session, "A1:B3", "sortDown", "");
    assert_eq!(
        texts(&session, "A1 A2 A3 B1 B2 B3"),
        ["3", "2", "1", "z", "x", "y"]
    );
    tool(&mut session, "A2", "sortUp", "");
    assert_eq!(
        texts(&session, "A1 A2 A3 B1 B2 B3"),
        ["1", "2", "3", "y", "x", "z"]
    );
}

#[test]
fn what_cannot_be_done_changes_nothing() {
    let mut session = typed(&[("A1", "1")]);
    let before = Arc::clone(book(&session));
    for (page, area, tool, value) in [
        (0, "A1", "explode", ""),
        (0, "nowhere", "clear", ""),
        (1, "A1", "clear", ""),
        (0, "A1", "colour", ""),
        (0, "A1", "border", "wavy"),
        (0, "B2", "paste", ""),
    ] {
        let done = use_tool(&mut session, page, area, tool, value);
        assert!(done.is_err_and(|why| !why.is_empty()), "{tool} {area}");
    }
    assert!(set_cell(&mut session, 0, "A1", "=1+").is_err());
    assert!(set_cell(&mut session, 0, "nowhere", "1").is_err());
    assert!(Arc::ptr_eq(book(&session), &before));
}

#[test]
fn a_locked_cell_is_known_before_typing() {
    let bytes = io::save_bytes(book(&session(protect)), "a.xlsx").unwrap();
    let view = view_of("a.xlsx", &bytes, Limits::for_memory(0)).unwrap();
    let mut session = session(protect);
    for (cell, locked) in [
        ("A1", true),
        ("B1", false),
        ("C2", false),
        ("D1", true),
        ("E1", true),
    ] {
        assert_eq!(view.locked(0, cell), locked, "{cell}");
        assert_eq!(set_cell(&mut session, 0, cell, "1").is_err(), locked, "{cell}");
    }
    assert!(!view.locked(0, "nowhere") && !view.locked(1, "A1"));
    let open = io::save_bytes(&Workbook::new(), "a.xlsx").unwrap();
    let open = view_of("a.xlsx", &open, Limits::for_memory(0)).unwrap();
    assert!(!open.locked(0, "A1"));
}

#[test]
fn a_formula_is_refused_for_the_reason_shown_before() {
    let mut session = typed(&[]);
    let sum = "SUM(number1, [number2], ...)";
    for (input, problem) in [
        ("=SUM(", Some(sum)),
        ("=2*(1+SUM())", Some(sum)),
        ("=SUM()+ABS()", Some(sum)),
        (
            "=IF()",
            Some("IF(logical_test, [value_if_true], [value_if_false])"),
        ),
        ("=SUM(1,2", None),
        ("=1+2", None),
        ("=NOSUCH(1)", None),
        ("=1+PY(1)", None),
        ("plain text", None),
        ("+5+", None),
        ("+1*2", None),
        ("-1,5", None),
        ("+358 40/2", None),
        ("- (maybe)", None),
        ("", None),
    ] {
        assert_eq!(formula_problem(input).as_deref(), problem, "{input}");
        assert_eq!(
            set_cell(&mut session, 0, "A1", input).is_err(),
            problem.is_some(),
            "{input}"
        );
    }
    for broken in ["=1+", "=", "=)", "=\"open", "=PY(1)"] {
        assert!(
            formula_problem(broken).is_some_and(|why| !why.is_empty()),
            "{broken}"
        );
        assert!(set_cell(&mut session, 0, "A1", broken).is_err(), "{broken}");
    }
}

#[test]
fn a_formula_with_a_decimal_comma_is_a_mistake_with_every_sign_in_front() {
    for input in [
        "=1,5*2", "+B1*1,5", "-1,5*2", "-1,5/2", "+1,5^2", "+A1+1,5", "-1,5-2",
    ] {
        assert!(formula_problem(input).is_some(), "{input}");
    }
    for input in ["-1,5", "+1,5", "-1,5e-3", "-1,5 cm - 2", "+A1+1.5"] {
        assert_eq!(formula_problem(input), None, "{input}");
    }
}

#[test]
fn a_hostile_formula_is_answered() {
    let ask = || {
        let deep = |open: &str, close: &str, times: usize| {
            formula_problem(&format!("={}1{}", open.repeat(times), close.repeat(times))).is_some()
        };
        assert!(deep("(", ")", 100_000));
        assert!(deep("(", "", 100_000));
        assert!(deep("(", ")", 4_000));
        assert!(deep("SUM(", "", 2_000));
        assert!(deep("-", "", 8_000));
        assert!(!deep("1+", "", 4_000));
        assert!(!deep("(", ")", 100));
    };
    let thread = std::thread::Builder::new().stack_size(OWN_THREAD_STACK);
    thread.spawn(ask).unwrap().join().unwrap();
}

#[test]
fn every_function_is_listed_once_by_name() {
    let list = functions();
    assert!(list.windows(2).all(|pair| pair[0].0 < pair[1].0));
    for name in ["SUM", "IF", "INDEX", "SUBTOTAL", "XLOOKUP"] {
        let signature = list.iter().find(|(known, _)| known == name).map(|(_, text)| text);
        assert!(
            signature.is_some_and(|text| text.starts_with(&format!("{name}("))),
            "{name}"
        );
    }
    assert!(list
        .iter()
        .all(|(name, signature)| !name.is_empty() && !signature.is_empty()));
}

#[test]
fn a_result_is_shown_without_changing_the_copy() {
    let real = typed(&[("A1", "2"), ("B1", "=A1")]);
    let mut scratch = Scratch::new();
    scratch.load(book(&real));
    let before = Arc::clone(scratch.book().unwrap());
    assert_eq!(scratch.result(0, "C1", "=A1*2").as_deref(), Some("4"));
    assert_eq!(
        scratch.result(0, "C1", "=DATE(2026,12,29)").as_deref(),
        Some("12/29/2026")
    );
    assert_eq!(scratch.result(0, "C1", "=1/0").as_deref(), Some("#DIV/0!"));
    assert_eq!(scratch.result(0, "C1", "=SUM("), None);
    assert_eq!(scratch.result(1, "C1", "=1"), None);
    assert!(Arc::ptr_eq(scratch.book().unwrap(), &before));
}

#[test]
fn copied_text_comes_from_the_page_that_shows() {
    let mut session = session(three_sheets);
    set_cell(&mut session, 1, "A1", "a \"b\"").unwrap();
    set_cell(&mut session, 1, "B1", "1.5").unwrap();
    set_cell(&mut session, 1, "A2", "a \"b\"\nc").unwrap();
    assert_eq!(copied(&session), None);
    use_tool(&mut session, 1, "A1:B2", "copy", "").unwrap();
    assert_eq!(
        copied(&session).as_deref(),
        Some("a \"b\"\t1.5\n\"a \"\"b\"\"\nc\"\t\n")
    );
}

#[test]
fn copied_text_leaves_out_hidden_rows_and_the_end_of_a_huge_area() {
    let mut session = typed(&[("A1", "1"), ("A2", "2"), ("A3", "3")]);
    use_tool(&mut session, 0, "A2", "copy", "").unwrap();
    session.execute("home.hideRows", json!({"rows": "2:2"})).unwrap();
    tool(&mut session, "A1:A3", "copy", "");
    assert_eq!(copied(&session).as_deref(), Some("1\n3\n"));
    tool(&mut session, "A1:ALM2001", "copy", "");
    let text = copied(&session).unwrap();
    let mut rows = text.lines();
    assert_eq!(rows.next().map(|row| row.split('\t').count()), Some(1000));
    assert_eq!(rows.count(), 1998);
}

#[test]
fn copied_text_of_a_huge_area_holds_nothing_beside_it() {
    for (area, beside, rows, columns) in [("A1:CV20001", "CW1", 2000, 100), ("B1:XFD150", "B151", 150, 1000)]
    {
        let mut session = typed(&[("A1", "in"), ("B1", "in"), (beside, "beside")]);
        tool(&mut session, area, "copy", "");
        let text = copied(&session).unwrap();
        assert!(text.starts_with("in\t") && !text.contains("beside"), "{area}");
        assert_eq!(text.lines().count(), rows, "{area}");
        assert!(
            text.lines().all(|row| row.split('\t').count() == columns),
            "{area}"
        );
    }
}

#[test]
fn copied_text_is_read_back_as_the_same_values() {
    let shown = [
        ("en_US", "1,234.50", "1.234", "12/5/2026", "12.50%"),
        ("de_DE", "1.234,50", "1,234", "05.12.2026", "12,50%"),
        ("en_GB", "1,234.50", "1.234", "05/12/2026", "12.50%"),
    ];
    for (tag, amount, number, date, share) in shown {
        let mut session = session(|book| {
            let cells = [
                (1234.5, "#,##0.00"),
                (1.234, "General"),
                (46361.0, "m/d/yyyy"),
                (0.125, "0.00%"),
            ];
            for (column, (value, format)) in cells.into_iter().enumerate() {
                let style = book
                    .styles
                    .derive(StyleId::default(), |style| style.num_fmt = NumFmt::new(format));
                let mut cell = Cell::value(Value::Number(value));
                cell.style = style;
                let at = CellRef::new(0, u32::try_from(column).unwrap());
                book.sheet_mut(0).unwrap().set_cell(at, cell);
            }
        });
        session.set_system_region(known(tag).region());
        tool(&mut session, "A1:D1", "cut", "");
        let text = copied(&session).unwrap();
        assert_eq!(text, format!("{amount}\t{number}\t{date}\t{share}\n"));
        for (row, paste) in [(3, "pasteOwn"), (5, "pasteOwn"), (7, "paste")] {
            tool(&mut session, &format!("A{row}"), paste, &text);
            for (column, wanted) in ["A", "B", "C", "D"]
                .into_iter()
                .zip([1234.5, 1.234, 46361.0, 0.125])
            {
                let cell = format!("{column}{row}");
                assert_eq!(value(&session, &cell), Value::Number(wanted), "{tag} {cell}");
            }
        }
    }
}

#[test]
fn a_copy_takes_the_region_and_leaves_the_book_as_it_is() {
    let mut real = typed(&[("A1", "2.5")]);
    real.set_system_region(known("de_DE").region());
    let before = Arc::clone(book(&real));
    let mut scratch = Scratch::new();
    scratch.load(book(&real));
    assert_eq!(scratch.book().unwrap().calc.mode, CalcMode::Manual);
    assert_eq!(scratch.result(0, "B1", "3,5").as_deref(), Some("3,5"));
    assert_eq!(scratch.result(0, "B1", "=A1*3").as_deref(), Some("7,5"));
    assert!(Arc::ptr_eq(book(&real), &before));
    assert_eq!(before.calc.mode, CalcMode::Automatic);
}

#[test]
fn an_open_document_takes_both_kinds_of_change() {
    let bytes = io::save_bytes(&Workbook::new(), "a.xlsx").unwrap();
    let limits = Limits::for_memory(0);
    let mut open = crate::session::Session::from_bytes("a.xlsx", &bytes, limits, &Locale::default()).unwrap();
    let cell = |input: &str| Change::Cell {
        page: 0,
        cell: "A1".to_owned(),
        input: input.to_owned(),
    };
    let area = |tool: &str| Change::Area {
        page: 0,
        area: "A1:A2".to_owned(),
        tool: tool.to_owned(),
        value: String::new(),
    };
    assert_eq!(open.step(1, &cell("5")), Ok(()));
    assert_eq!(open.step(1, &area("fillDown")), Ok(()));
    assert_eq!(open.view().unwrap().sum(0, "A1:A2").as_deref(), Some("10"));
    assert!(open
        .step(1, &cell("=1+"))
        .is_err_and(|refusal| !refusal.0.is_empty()));
    assert_eq!(
        open.step(1, &area("explode")),
        Err(Refusal("no such tool".to_owned()))
    );
}

#[test]
fn a_percentage_is_offered_as_one_and_read_back() {
    let numbers = ["1.5", "0.07", "0.5", "-2", "0.125", "0", "12345.678"];
    for (locale, wanted) in [
        (known("en_US"), "12.5%"),
        (finnish(), "12,5%"),
        (known("de_DE"), "12,5%"),
    ] {
        let mut session = session(|_| {});
        for (row, number) in numbers.iter().enumerate() {
            set_cell(&mut session, 0, &format!("A{}", row + 1), number).unwrap();
        }
        tool(&mut session, "A1:B7", "number", "0.0%");
        session.set_system_region(locale.region());
        for row in 1..=7 {
            let input = offer(&session, &format!("A{row}"));
            set_cell(&mut session, 0, &format!("B{row}"), &input).unwrap();
            assert_eq!(
                value(&session, &format!("B{row}")),
                value(&session, &format!("A{row}")),
                "{input}"
            );
        }
        assert_eq!(offer(&session, "A5"), wanted);
        set_cell(&mut session, 0, "A1", "160%").unwrap();
        assert_eq!(value(&session, "A1"), Value::Number(1.6));
    }
}

fn offer(session: &Session, cell: &str) -> String {
    let book = book(session);
    offered(book, book.sheet(0).unwrap(), CellRef::parse(cell).unwrap())
}

fn value(session: &Session, cell: &str) -> Value {
    let sheet = book(session).sheet(0).unwrap();
    sheet.value(CellRef::parse(cell).unwrap())
}

#[test]
fn pasted_text_goes_into_text_cells_and_quoted_cells_as_it_is() {
    let mut session = session(|_| {});
    session.set_system_region(finnish().region());
    tool(&mut session, "B2", "number", "@");
    tool(&mut session, "A1", "paste", "1,5\t1,5\r\n2,5\t5.12.2026");
    assert_eq!(value(&session, "A1"), Value::Number(1.5));
    assert_eq!(value(&session, "A2"), Value::Number(2.5));
    assert_eq!(value(&session, "B1"), Value::Number(1.5));
    assert_eq!(value(&session, "B2"), Value::text("5.12.2026"));
    tool(
        &mut session,
        "D1",
        "paste",
        "\"a \"\"b\"\"\n1,5\nc\"\t1,5\n\"open 1,5\t2,5",
    );
    assert_eq!(value(&session, "D1"), Value::text("a \"b\"\n1,5\nc"));
    assert_eq!(value(&session, "E1"), Value::Number(1.5));
    assert_eq!(value(&session, "D2"), Value::text("\"open 1,5"));
    assert_eq!(value(&session, "E2"), Value::Number(2.5));
}

#[test]
fn own_cells_are_pasted_whatever_text_the_phone_holds_for_them() {
    let mut session = typed(&[("A1", "5"), ("B1", "=A1*10")]);
    tool(&mut session, "A1:B1", "cut", "");
    tool(&mut session, "A3", "pasteOwn", "5\t10\n");
    assert_eq!(texts(&session, "A1 B1 A3 B3"), ["", "", "5", "50"]);
    assert_eq!(offer(&session, "B3"), "=A3*10");
    tool(&mut session, "A5", "pasteOwn", "5\t10\n");
    assert_eq!(texts(&session, "A5 B5"), ["5", "10"]);
    assert_eq!(offer(&session, "B5"), "10");
}

#[test]
fn a_cell_inside_an_array_is_known_before_typing() {
    let mut session = session(|book| {
        let mut formula = Formula::new("ROW(1:3)");
        formula.array = RangeRef::parse("A1:A3");
        let sheet = book.sheet_mut(0).unwrap();
        sheet.set_cell(CellRef::parse("A1").unwrap(), Cell::formula(formula));
    });
    set_cell(&mut session, 0, "C1", "=SEQUENCE(3)").unwrap();
    for (cell, locked) in [
        ("A1", false),
        ("A2", true),
        ("A3", true),
        ("A4", false),
        ("B2", false),
        ("C2", false),
    ] {
        let view = BookView::new(Arc::clone(book(&session)), 1024);
        assert_eq!(view.locked(0, cell), locked, "{cell}");
        let mut other = typed(&[]);
        other.doc_mut().unwrap().wb = Arc::clone(book(&session));
        assert_eq!(set_cell(&mut other, 0, cell, "9").is_err(), locked, "{cell}");
    }
}

#[test]
fn a_cell_for_text_is_known_and_takes_what_looks_like_a_formula() {
    let mut session = session(|_| {});
    tool(&mut session, "A1", "number", "@");
    let view = BookView::new(Arc::clone(book(&session)), 1024);
    assert_eq!(
        [view.keeps_text(0, "A1"), view.keeps_text(0, "A2")],
        [true, false]
    );
    assert!(!view.keeps_text(1, "A1") && !view.keeps_text(0, "nowhere"));
    set_cell(&mut session, 0, "A1", "=> see below").unwrap();
    assert_eq!(value(&session, "A1"), Value::text("=> see below"));
}
