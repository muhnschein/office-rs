// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use crate::sheets::{
    book, book_with, look, number, row, sheet, stylesheet, workbook, BOOK, BOOK_RELS, FONT, LINKS, SHEET1,
};
use keep::{How, Kind, Saved};

const SHEET2: &str = "xl/worksheets/sheet2.xml";
const X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";

fn newer(inside: &str) -> String {
    format!(
        "<extLst><ext uri=\"new\"><x14:conditionalFormattings xmlns:x14=\"{X14}\" xmlns:xm=\"xm\">{inside}\
         </x14:conditionalFormattings></ext></extLst>"
    )
}

fn newer_rule(head: &str, at: &str) -> String {
    format!(
        "<x14:conditionalFormatting><x14:cfRule type=\"dataBar\" {head}/><xm:sqref>{at}</xm:sqref></x14:conditionalFormatting>"
    )
}

const TWIN: &str = "<extLst><ext uri=\"twin\"><y:id xmlns:y=\"y\">{K}</y:id></ext></extLst>";

fn bar(at: &str, twin: &str) -> String {
    format!(
        "<conditionalFormatting sqref=\"{at}\"><cfRule type=\"dataBar\" priority=\"1\">{twin}</cfRule></conditionalFormatting>"
    )
}

fn rows(values: &[(u32, u32)]) -> String {
    let own = |(at, value): &(u32, u32)| row(*at, &number(&format!("B{at}"), *value));
    values.iter().map(own).collect()
}

const EXT: (&str, &str) = ("<extLst>", "</extLst>");
const THREE: &[(u32, u32)] = &[(1, 5), (2, 6), (3, 7)];
const FIRST_ADDED: &[(u32, u32)] = &[(2, 5), (3, 6), (4, 7)];
const SECOND_ADDED: &[(u32, u32)] = &[(1, 5), (3, 6), (4, 7)];

fn with_rules(old: &str, rules: &str, new: &str, moved: &str) -> Saved {
    let ext = newer(rules);
    let original = book(&rows(THREE), &format!("{old}{ext}"));
    let engine = Engine::default().cutting(EXT.0, EXT.1);
    engine.save(&original, |parts| put(parts, SHEET1, &sheet(new, moved)))
}

fn sheet_of(saved: &Saved) -> String {
    text_of(&unzip(&saved.bytes), SHEET1).to_owned()
}

#[test]
fn a_newer_rule_moves_with_the_old_one_it_belongs_to() {
    let rule = newer_rule("id=\"{K}\"", "B1:B3");
    let saved = with_rules(&bar("B1:B3", TWIN), &rule, &rows(FIRST_ADDED), &bar("B2:B4", ""));
    let got = sheet_of(&saved);
    assert!(got.contains(&newer(&newer_rule("id=\"{K}\"", "B2:B4"))), "{got}");
    assert!(got.contains(TWIN));
    assert_eq!(lost(&saved), vec![]);
    assert_eq!(saved.how, How::Woven);
}

#[test]
fn a_newer_rule_goes_with_the_old_one_it_belongs_to() {
    let rule = newer_rule("id=\"{K}\"", "B1:B3");
    let saved = with_rules(&bar("B1:B3", TWIN), &rule, &rows(THREE), "");
    let got = sheet_of(&saved);
    assert!(!got.contains("ext uri"), "{got}");
    assert_eq!(lost(&saved), vec![]);
}

#[test]
fn a_newer_rule_that_cannot_follow_goes_and_is_named() {
    let (low, high) = (
        newer_rule("id=\"{A}\" priority=\"2\"", "B1:B1"),
        newer_rule("id=\"{B}\" priority=\"3\"", "$B$1:B3"),
    );
    let saved = with_rules("", &format!("{low}{high}"), &rows(SECOND_ADDED), "");
    let got = sheet_of(&saved);
    assert!(got.contains(&newer(&low)), "{got}");
    assert_eq!(lost(&saved), vec![(Kind::FormatRules, 1)]);
}

#[test]
fn newer_rules_stay_while_no_cell_moves() {
    let rule = newer_rule("id=\"{A}\" priority=\"2\"", "B1:B3");
    let changed = rows(&[(1, 5), (2, 60), (3, 7), (9, 9)]);
    let saved = with_rules("", &rule, &changed, "");
    assert!(sheet_of(&saved).contains(&newer(&rule)));
    assert_eq!(lost(&saved), vec![]);
}

#[test]
fn a_new_column_drops_only_the_newer_rules_behind_it() {
    let cells = |at: &[&str]| -> String {
        let all = at.iter().zip(1..);
        row(1, &all.map(|(at, value)| number(at, value)).collect::<String>())
    };
    let (left, right) = (
        newer_rule("priority=\"2\"", "A1:B1"),
        newer_rule("priority=\"3\"", "C1"),
    );
    let ext = newer(&format!("{left}{right}"));
    let original = book(&cells(&["A1", "B1", "C1"]), &ext);
    let saved = Engine::default().cutting(EXT.0, EXT.1).save(&original, |parts| {
        put(parts, SHEET1, &sheet(&cells(&["A1", "B1", "D1"]), ""));
    });
    assert!(sheet_of(&saved).contains(&newer(&left)));
    assert_eq!(lost(&saved), vec![(Kind::FormatRules, 1)]);
}

fn sparks(all: &[(&str, &str)]) -> String {
    let own = |(from, at): &(&str, &str)| {
        format!("<x14:sparkline><xm:f>{from}</xm:f><xm:sqref>{at}</xm:sqref></x14:sparkline>")
    };
    let all: String = all.iter().map(own).collect();
    format!(
        "<extLst><ext uri=\"sparks\"><x14:sparklineGroups xmlns:x14=\"{X14}\" xmlns:xm=\"xm\"><x14:sparklineGroup>\
         <x14:sparklines>{all}</x14:sparklines></x14:sparklineGroup></x14:sparklineGroups></ext></extLst>"
    )
}

#[test]
fn a_sparkline_whose_source_moved_goes_and_is_named() {
    let ext = sparks(&[("One!A1:B1", "C1"), ("One!A3:B3", "C1")]);
    let engine = Engine::default().cutting(EXT.0, EXT.1);
    let saved = engine.save(&book(&rows(THREE), &ext), |parts| {
        put(parts, SHEET1, &sheet(&rows(SECOND_ADDED), ""));
    });
    assert!(sheet_of(&saved).contains(&sparks(&[("One!A1:B1", "C1")])));
    assert_eq!(lost(&saved), vec![(Kind::Charts, 1)]);
}

#[test]
fn a_newer_rule_the_engine_moved_itself_stays() {
    let ext = |at: &str| newer(&newer_rule("priority=\"2\"", at));
    let original = book(&rows(THREE), &ext("B1:B3"));
    let edit = |parts: &mut Parts| put(parts, SHEET1, &sheet(&rows(FIRST_ADDED), &ext("B2:B4")));
    weaves(&Engine::default(), &original, edit, edit);
}

const SECRET: &str = "<protection locked=\"0\"/>";

#[test]
fn moved_cells_with_a_look_the_engine_cannot_tell_apart_are_named() {
    let open = look(0, 0).replace("/>", &format!(">{SECRET}</xf>"));
    let looks = stylesheet("", FONT, &format!("{}{}{open}", look(0, 0), look(0, 0)), "");
    let cell = |at: &str, look: u32, value: u32| format!("<c r=\"{at}\" s=\"{look}\"><v>{value}</v></c>");
    let data = |first: u32| {
        let own = |(i, look): (u32, u32)| row(first + i, &cell(&format!("A{}", first + i), look, 5 + i));
        [(0, 1), (1, 2), (2, 1)].map(own).concat()
    };
    let original = book_with(&data(1), "", &looks, LINKS, &[]);
    let engine = Engine::new(&[SECRET]);
    let moved = engine.save(&original, |parts| put(parts, SHEET1, &sheet(&data(2), "")));
    assert_eq!(lost(&moved), vec![(Kind::Formatting, 1)]);
    let changed = engine.save(&original, |parts| swap(parts, SHEET1, "<v>6</v>", "<v>8</v>"));
    assert_eq!(lost(&changed), vec![]);
}

fn columns(all: &[(&str, &str)]) -> String {
    let own = |(span, more): &(&str, &str)| {
        let (min, max) = span.split_once(':').unwrap();
        format!("<col min=\"{min}\" max=\"{max}\" {more}/>")
    };
    let all: String = all.iter().map(own).collect();
    format!("<cols>{all}</cols>")
}

fn with_columns(all: &str) -> Parts {
    let mut parts = book(&rows(THREE), "");
    swap(&mut parts, SHEET1, "<sheetData>", &format!("{all}<sheetData>"));
    parts
}

const FOLDED: &str = " outlineLevel=\"1\"";

#[test]
fn one_new_width_leaves_the_other_columns_alone() {
    let folded = format!("width=\"9\"{FOLDED}");
    let original = with_columns(&columns(&[("1:1", &folded), ("4:4", "width=\"9\"")]));
    let engine = Engine::new(&[FOLDED]);
    let wide = |parts: &mut Parts| {
        let from = "<col min=\"4\" max=\"4\" width=\"9\"/>";
        let to = "<col min=\"2\" max=\"2\" width=\"7\"/><col min=\"4\" max=\"4\" width=\"12\"/>";
        swap(parts, SHEET1, from, to);
    };
    weaves(&engine, &original, wide, wide);
}

#[test]
fn columns_the_engine_groups_another_way_are_replaced_and_named() {
    let folded = format!("width=\"9\"{FOLDED}");
    let old = columns(&[("1:1", &folded), ("2:2", "width=\"9\"")]);
    let engine = Engine::default().turning(&old, &columns(&[("1:2", "width=\"9\"")]));
    let new = columns(&[("1:2", "width=\"8\"")]);
    let saved = engine.save(&with_columns(&old), |parts| {
        swap(parts, SHEET1, &columns(&[("1:2", "width=\"9\"")]), &new);
    });
    assert_eq!(saved.how, How::Woven);
    assert!(sheet_of(&saved).contains(&new));
    assert_eq!(lost(&saved), vec![(Kind::Formatting, 1)]);
}

const ONE: (&str, &str, &str) = ("One", "1", "rId1");
const TWO: (&str, &str, &str) = ("Two", "2", "rId2");
const BOTH: &[(&str, &str, &str)] = &[
    ("rId1", "worksheet", "worksheets/sheet1.xml"),
    ("rId2", "worksheet", "worksheets/sheet2.xml"),
];

fn name(name: &str, sheet: &str, at: &str) -> String {
    format!("<definedName name=\"{name}\" localSheetId=\"{sheet}\" hidden=\"1\">{at}</definedName>")
}

const FILTER: &str = "_xlnm._FilterDatabase";

fn two_sheets(names: &str) -> Parts {
    with_main(
        BOOK,
        &[
            (
                BOOK,
                &workbook(&[ONE, TWO], &format!("<definedNames>{names}</definedNames>")),
            ),
            (BOOK_RELS, &rels(BOTH)),
            (SHEET1, &sheet(&rows(THREE), "")),
            (SHEET2, &sheet(&rows(THREE), "")),
        ],
    )
}

fn hidden_names() -> [String; 3] {
    [
        name(FILTER, "0", "One!$A$1"),
        name(FILTER, "1", "Two!$A$1"),
        name("own", "1", "Two!$A$2"),
    ]
}

fn list_of(saved: &Saved) -> String {
    text_of(&unzip(&saved.bytes), BOOK).to_owned()
}

#[test]
fn a_hidden_name_follows_its_sheet_to_another_place() {
    let hidden = hidden_names();
    let engine = Engine::default().cutting("<definedName ", "</definedName>");
    let saved = engine.save(&two_sheets(&hidden.concat()), |parts| {
        put(
            parts,
            BOOK,
            &workbook(&[TWO, ONE], "<definedNames></definedNames>"),
        );
    });
    let moved = [
        name(FILTER, "1", "One!$A$1"),
        name(FILTER, "0", "Two!$A$1"),
        name("own", "0", "Two!$A$2"),
    ];
    assert!(list_of(&saved).contains(&moved.concat()), "{}", list_of(&saved));
    assert_eq!(lost(&saved), vec![]);
}

#[test]
fn a_hidden_name_goes_with_its_sheet_and_the_others_count_on() {
    let hidden = hidden_names();
    let engine = Engine::default().cutting("<definedName ", "</definedName>");
    let saved = engine.save(&two_sheets(&hidden.concat()), |parts| {
        put(parts, BOOK, &workbook(&[TWO], "<definedNames></definedNames>"));
        put(parts, BOOK_RELS, &rels(&BOTH[1..]));
        parts.remove(SHEET1);
    });
    let left = [name(FILTER, "0", "Two!$A$1"), name("own", "0", "Two!$A$2")];
    let wanted = format!("<definedNames>{}</definedNames>", left.concat());
    assert!(list_of(&saved).contains(&wanted), "{}", list_of(&saved));
    assert_eq!(lost(&saved), vec![]);
}

#[test]
fn the_filter_name_of_a_renamed_sheet_goes_quietly() {
    let hidden = hidden_names();
    let engine = Engine::default().cutting("<definedName ", "</definedName>");
    let saved = engine.save(&two_sheets(&hidden.concat()), |parts| {
        swap(parts, BOOK, "name=\"Two\"", "name=\"Deux\"");
    });
    let left = [name(FILTER, "0", "One!$A$1"), name("own", "1", "Two!$A$2")];
    assert!(list_of(&saved).contains(&left.concat()), "{}", list_of(&saved));
    assert_eq!(lost(&saved), vec![]);
}

#[test]
fn the_first_sheet_in_view_stays_the_same_sheet() {
    let first = " firstSheet=\"1\"";
    let views = format!("<bookViews><workbookView{first} activeTab=\"0\"/></bookViews>");
    let mut original = two_sheets("");
    swap(&mut original, BOOK, "<sheets>", &format!("{views}<sheets>"));
    let engine = Engine::default().cutting(" firstSheet=\"", "\"");
    let order = |parts: &mut Parts, to: [(&str, &str, &str); 2]| {
        let from = workbook(&[ONE, TWO], "");
        let list = |all: &str| {
            let (_, rest) = all.split_once("<sheets>").unwrap();
            rest.split_once("</sheets>").unwrap().0.to_owned()
        };
        swap(parts, BOOK, &list(&from), &list(&workbook(&to, "")));
    };
    let saved = engine.save(&original, |parts| order(parts, [TWO, ONE]));
    let got = list_of(&saved);
    assert!(got.contains("firstSheet=\"0\" activeTab=\"0\""), "{got}");
}

const VML: &str = "xl/drawings/vmlDrawing1.vml";

fn boxes(all: &[(u32, &str)]) -> String {
    let own = |(row, more): &(u32, &str)| {
        format!(
            "<v:shape{more}><x:ClientData><x:Row>{row}</x:Row><x:Column>1</x:Column></x:ClientData></v:shape>"
        )
    };
    let all: String = all.iter().map(own).collect();
    format!("<xml xmlns:v=\"v\" xmlns:x=\"x\">{all}</xml>")
}

#[test]
fn a_comment_box_moves_with_its_cell() {
    let (red, blue) = (" fill=\"red\"", " fill=\"blue\"");
    let link = "<legacyDrawing r:id=\"rId1\"/>";
    let mut original = book(&rows(THREE), link);
    let links = rels(&[("rId1", "vmlDrawing", "../drawings/vmlDrawing1.vml")]);
    put(&mut original, "xl/worksheets/_rels/sheet1.xml.rels", &links);
    put(&mut original, VML, &boxes(&[(0, red), (1, blue)]));
    let engine = Engine::default().cutting(" fill=\"", "\"");
    let edit = |parts: &mut Parts| put(parts, VML, &boxes(&[(2, ""), (3, "")]));
    weaves(&engine, &original, edit, |parts| {
        put(parts, VML, &boxes(&[(2, red), (3, blue)]));
    });
}

#[test]
fn a_view_whose_first_sheet_goes_stays_a_view() {
    let views = "<bookViews><workbookView firstSheet=\"0\" activeTab=\"0\"/></bookViews>";
    let mut original = two_sheets("");
    swap(&mut original, BOOK, "<sheets>", &format!("{views}<sheets>"));
    let saved = Engine::default().save(&original, |parts| {
        swap(
            parts,
            BOOK,
            "<sheet name=\"One\" sheetId=\"1\" r:id=\"rId1\"/>",
            "",
        );
        swap(parts, BOOK, "firstSheet=\"0\" ", "");
        put(parts, BOOK_RELS, &rels(&BOTH[1..]));
        parts.remove(SHEET1);
    });
    assert_eq!(saved.how, How::Woven);
    assert!(list_of(&saved).contains("activeTab=\"0\""), "{}", list_of(&saved));
}

#[test]
fn cells_that_move_up_with_a_look_the_engine_cannot_tell_apart_are_named() {
    let open = look(0, 0).replace("/>", &format!(">{SECRET}</xf>"));
    let looks = stylesheet("", FONT, &format!("{}{open}", look(0, 0)), "");
    let data = |all: &[(u32, u32)]| -> String {
        let own = |(at, (look, value)): (u32, &(u32, u32))| {
            row(at, &format!("<c r=\"A{at}\" s=\"{look}\"><v>{value}</v></c>"))
        };
        (1..).zip(all).map(own).collect()
    };
    let original = book_with(&data(&[(0, 5), (1, 6), (0, 7)]), "", &looks, LINKS, &[]);
    let saved = Engine::new(&[SECRET]).save(&original, |parts| {
        put(parts, SHEET1, &sheet(&data(&[(1, 6), (0, 7)]), ""));
    });
    assert_eq!(lost(&saved), vec![(Kind::Formatting, 1)]);
}

fn note_links(all: &[&str]) -> String {
    let own = |at: &&str| format!("<hyperlink ref=\"{at}\" display=\"note\"/>");
    format!(
        "<hyperlinks>{}</hyperlinks>",
        all.iter().map(own).collect::<String>()
    )
}

fn after_a_new_row(after: &str) -> (String, Saved) {
    let engine = Engine::default().cutting("<hyperlinks>", "</hyperlinks>");
    let engine = engine.cutting("<sortState", "</sortState>");
    let saved = engine.save(&book(&rows(THREE), after), |parts| {
        put(parts, SHEET1, &sheet(&rows(SECOND_ADDED), ""));
    });
    assert_eq!(saved.how, How::Woven);
    (sheet_of(&saved), saved)
}

#[test]
fn a_link_without_a_target_whose_cell_moved_goes_and_is_named() {
    let (got, saved) = after_a_new_row(&note_links(&["A1", "B3"]));
    assert_eq!(got, sheet(&rows(SECOND_ADDED), &note_links(&["A1"])));
    assert_eq!(lost(&saved), vec![(Kind::Links, 1)]);
}

#[test]
fn the_last_link_left_behind_takes_its_list_along() {
    let (got, _) = after_a_new_row(&note_links(&["B3"]));
    assert_eq!(got, sheet(&rows(SECOND_ADDED), ""));
}

#[test]
fn a_sort_order_goes_when_one_of_its_places_moved() {
    let sorted =
        |at: &str, by: &str| format!("<sortState ref=\"{at}\"><sortCondition ref=\"{by}\"/></sortState>");
    let kept = |after: &str| after_a_new_row(after).0.contains("<sortState");
    assert!(kept(&sorted("A1:B1", "B1")));
    assert!(!kept(&sorted("A1:B3", "B1")));
    assert!(!kept(&sorted("A1:B1", "B1:B3")));
}

#[test]
fn places_without_rows_stay_when_nothing_moved() {
    let links = note_links(&["B:B"]);
    let engine = Engine::default().cutting("<hyperlinks>", "</hyperlinks>");
    let edit = |parts: &mut Parts| swap(parts, SHEET1, "<v>7</v>", "<v>8</v>");
    weaves(&engine, &book(&rows(THREE), &links), edit, edit);
}

#[test]
fn a_link_and_a_sort_order_the_engine_moved_itself_stay() {
    let after = |at: &str| {
        let sorted = format!("<sortState ref=\"A1:{at}\"><sortCondition ref=\"{at}\"/></sortState>");
        format!("{sorted}{}", note_links(&[at]))
    };
    let edit = |parts: &mut Parts| put(parts, SHEET1, &sheet(&rows(SECOND_ADDED), &after("B4")));
    weaves(&Engine::default(), &book(&rows(THREE), &after("B3")), edit, edit);
}

fn table(columns: &[&str], rows: &[(u32, u32)]) -> String {
    let own = |(at, from): &(u32, u32)| {
        let cells = columns.iter().map(|name| {
            let value = from * 10 + u32::from(name.as_bytes()[1]);
            number(&format!("{}{at}", name.split_at(1).0), value)
        });
        row(*at, &cells.collect::<String>())
    };
    rows.iter().map(own).collect()
}

fn rules_left(columns: &[&str], rows: &[(u32, u32)]) -> Vec<&'static str> {
    let rule = |at: &str| newer_rule("priority=\"2\"", at);
    let places = ["A1", "B1", "A3", "C3"];
    let ext = newer(&places.map(rule).concat());
    let original = book(&table(&["Aa", "Bb", "Cc"], &[(1, 1), (2, 2), (3, 3)]), &ext);
    let engine = Engine::default().cutting(EXT.0, EXT.1);
    let saved = engine.save(&original, |parts| {
        put(parts, SHEET1, &sheet(&table(columns, rows), ""));
    });
    let got = sheet_of(&saved);
    let left = places.into_iter().filter(|at| got.contains(&rule(at)));
    left.collect()
}

#[test]
fn a_column_that_goes_with_its_values_moves_what_is_behind_it() {
    let rows = [(1, 1), (2, 2), (3, 3)];
    assert_eq!(rules_left(&["Aa", "Bc"], &rows), ["A1", "A3"]);
}

#[test]
fn a_row_that_goes_with_its_values_moves_what_is_below_it() {
    let columns = ["Aa", "Bb", "Cc"];
    assert_eq!(rules_left(&columns, &[(1, 1), (2, 3)]), ["A1", "B1"]);
}

#[test]
fn a_new_row_is_seen_although_a_column_went_with_its_values() {
    let rows = [(1, 1), (3, 2), (4, 3)];
    assert_eq!(rules_left(&["Aa", "Bc"], &rows), ["A1"]);
}

#[test]
fn a_changed_value_moves_nothing() {
    let rows = [(1, 1), (2, 7), (3, 3)];
    assert_eq!(rules_left(&["Aa", "Bb", "Cc"], &rows), ["A1", "B1", "A3", "C3"]);
}
