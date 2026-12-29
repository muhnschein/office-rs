// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use crate::sheets::*;
use keep::How;

const STRINGS: &str = "xl/sharedStrings.xml";
const RUNS: &str = "<r><rPr><b/></rPr><t>b</t></r>";

fn forgetful() -> Engine {
    Engine::default()
        .turning(" s=\"1\"", "")
        .turning(RUNS, "<t>b</t>")
}

fn prefixed(cells: &str) -> Parts {
    let own = look(0, 0).replace("/>", " quotePrefix=\"1\"/>");
    let styles = stylesheet("", FONT, &format!("{}{own}", look(0, 0)), "");
    book_with(&row(1, cells), "", &styles, LINKS, &[])
}

fn cells(all: &[String]) -> String {
    sheet(&row(1, &all.concat()), "")
}

fn own_look(cell: &str) -> String {
    cell.replacen("\">", "\" s=\"1\">", 1)
}

fn moved_to(all: &[String]) -> String {
    let original = prefixed(&format!("{}{}", number("A1", 5), own_look(&number("B1", 7))));
    let edit = |parts: &mut Parts| put(parts, SHEET1, &cells(all));
    let saved = forgetful().save(&original, edit);
    assert_eq!(saved.how, How::Woven);
    text_of(&unzip(&saved.bytes), SHEET1).to_string()
}

#[test]
fn a_cell_that_moves_over_another_keeps_the_look_the_engine_forgets() {
    let got = moved_to(&[number("A1", 7)]);
    assert!(got.contains("<c s=\"1\" r=\"A1\"><v>7</v>"), "{got}");
}

#[test]
fn a_cell_that_moves_over_one_of_another_look_brings_its_own() {
    let quoted = look(0, 0).replace("/>", " quotePrefix=\"1\"/>");
    let locked = look(0, 0).replace("/>", " pivotButton=\"1\"/>");
    let styles = stylesheet("", FONT, &[look(0, 0), quoted, locked].concat(), "");
    let other = number("B1", 7).replacen("\">", "\" s=\"2\">", 1);
    let data = row(1, &format!("{}{other}", own_look(&number("A1", 5))));
    let original = book_with(&data, "", &styles, LINKS, &[]);
    let engine = forgetful().turning(" s=\"2\"", "");
    let saved = engine.save(&original, |parts| put(parts, SHEET1, &cells(&[number("A1", 7)])));
    assert_eq!(saved.how, How::Woven);
    let got = unzip(&saved.bytes);
    assert_eq!(text_of(&got, SHEET1), cells(&[other.replace("B1", "A1")]));
}

#[test]
fn a_cell_that_moves_to_a_free_place_keeps_the_look_the_engine_forgets() {
    let got = moved_to(&[number("B1", 5), number("C1", 7)]);
    assert!(got.contains("<c s=\"1\" r=\"C1\"><v>7</v>"), "{got}");
    assert_eq!(got.matches("s=\"1\"").count(), 1, "{got}");
}

#[test]
fn a_moved_cell_like_two_of_different_looks_gets_neither_of_them() {
    let all = [number("A1", 5), number("B1", 7), own_look(&number("C1", 7))];
    let moved = [number("A1", 7), number("B1", 7)];
    let original = prefixed(&all.concat());
    let edit = |parts: &mut Parts| put(parts, SHEET1, &cells(&moved));
    let got = unzip(&forgetful().save(&original, edit).bytes);
    assert_eq!(text_of(&got, SHEET1), cells(&moved));
}

#[test]
fn a_text_that_moves_to_another_row_keeps_the_runs_the_engine_forgets() {
    let rows = |one: &str, two: &str| sheet(&format!("{}{}", row(1, one), row(2, two)), "");
    let mut original = prefixed("");
    swap(&mut original, STRINGS, "<t>b</t>", RUNS);
    put(&mut original, SHEET1, &rows(&number("A1", 5), &text("A2", 1)));
    let edit = |parts: &mut Parts| put(parts, SHEET1, &rows(&text("A1", 0), &number("A2", 5)));
    let engine = forgetful()
        .turning("<si><t>a</t></si>", "")
        .turning("<v>1</v>", "<v>0</v>");
    let saved = engine.save(&original, edit);
    assert_eq!(saved.how, How::Woven);
    let got = unzip(&saved.bytes);
    assert_eq!(text_of(&got, STRINGS), text_of(&original, STRINGS));
    assert!(text_of(&got, SHEET1).contains("<c t=\"s\" r=\"A1\"><v>1</v>"));
}

#[test]
fn a_look_the_engine_shows_differently_elsewhere_costs_no_more_than_the_sheet() {
    let styles = stylesheet(
        "",
        &format!("{FONT}<font><b/></font>"),
        &[look(0, 0), look(9, 0), look(0, 1)].concat(),
        "",
    );
    let cell = |at: &str, look: u32, value: u32| format!("<c r=\"{at}\" s=\"{look}\"><v>{value}</v></c>");
    let data = |last: &str| {
        row(
            1,
            &[cell("A1", 1, 5), cell("B1", 2, 3), last.to_string()].concat(),
        )
    };
    let original = book_with(&data(&cell("C1", 1, 7)), "", &styles, LINKS, &[]);
    let engine = Engine::default().turning(&cell("C1", 1, 7), &cell("C1", 2, 7));
    let edited = sheet(&data(&cell("D1", 2, 7)), "");
    let saved = engine.save(&original, |parts| put(parts, SHEET1, &edited));
    assert_eq!(saved.how, How::PartsReplaced);
    assert_eq!(text_of(&unzip(&saved.bytes), SHEET1), edited);
}
