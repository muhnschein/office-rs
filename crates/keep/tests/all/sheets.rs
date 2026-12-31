// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use keep::{How, Kind};

pub const BOOK: &str = "xl/workbook.xml";
pub const SHEET1: &str = "xl/worksheets/sheet1.xml";
pub const STYLES: &str = "xl/styles.xml";
const STRINGS: &str = "xl/sharedStrings.xml";

pub const FONT: &str = "<font><sz val=\"11\"/><color theme=\"1\"/></font>";
const PLAIN_FONT: &str = "<font><sz val=\"11\"/></font>";

pub fn stylesheet(formats: &str, fonts: &str, looks: &str, rules: &str) -> String {
    format!(
        "<styleSheet xmlns=\"{S}\">{formats}<fonts count=\"1\">{fonts}</fonts><fills count=\"1\"><fill/></fills>\
         <borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/>\
         </cellStyleXfs><cellXfs count=\"1\">{looks}</cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/>\
         </cellStyles>{rules}</styleSheet>"
    )
}

pub fn look(number: u32, font: u32) -> String {
    format!("<xf numFmtId=\"{number}\" fontId=\"{font}\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>")
}

pub fn sheet(data: &str, after: &str) -> String {
    format!("<worksheet xmlns=\"{S}\" xmlns:r=\"{R}\"><sheetData>{data}</sheetData>{after}</worksheet>")
}

fn strings(all: &[&str]) -> String {
    let items = all
        .iter()
        .map(|t| format!("<si><t>{t}</t></si>"))
        .collect::<Vec<_>>()
        .concat();
    let count = all.len();
    format!("<sst xmlns=\"{S}\" count=\"{count}\" uniqueCount=\"{count}\">{items}</sst>")
}

pub fn workbook(sheets: &[(&str, &str, &str)], after: &str) -> String {
    let all = sheets
        .iter()
        .map(|(name, id, rel)| format!("<sheet name=\"{name}\" sheetId=\"{id}\" r:id=\"{rel}\"/>"))
        .collect::<Vec<_>>()
        .concat();
    format!("<workbook xmlns=\"{S}\" xmlns:r=\"{R}\"><sheets>{all}</sheets>{after}</workbook>")
}

pub const LINKS: &[(&str, &str, &str)] = &[
    ("rId1", "worksheet", "worksheets/sheet1.xml"),
    ("rId2", "styles", "styles.xml"),
    ("rId3", "sharedStrings", "sharedStrings.xml"),
];
pub const BOOK_RELS: &str = "xl/_rels/workbook.xml.rels";

pub fn book(data: &str, after: &str) -> Parts {
    book_with(data, after, &stylesheet("", FONT, &look(0, 0), ""), LINKS, &[])
}

pub fn book_with(
    data: &str,
    after: &str,
    styles: &str,
    links: &[(&str, &str, &str)],
    more: &[(&str, &str)],
) -> Parts {
    let (list, links) = (workbook(&[("One", "1", "rId1")], ""), rels(links));
    let (cells, texts) = (sheet(data, after), strings(&["a", "b"]));
    let mut parts = vec![
        (BOOK, list.as_str()),
        (BOOK_RELS, links.as_str()),
        (SHEET1, cells.as_str()),
        (STYLES, styles),
        (STRINGS, texts.as_str()),
    ];
    parts.extend(more);
    with_main(BOOK, &parts)
}

pub fn row(at: u32, cells: &str) -> String {
    format!("<row r=\"{at}\">{cells}</row>")
}

pub fn number(at: &str, value: u32) -> String {
    format!("<c r=\"{at}\"><v>{value}</v></c>")
}

pub fn text(at: &str, index: u32) -> String {
    format!("<c r=\"{at}\" t=\"s\"><v>{index}</v></c>")
}

#[test]
fn a_changed_number_touches_one_cell() {
    let cells = format!("<c r=\"A1\" s=\"0\" ph=\"1\"><v>1</v></c>{}", number("B1", 2));
    let after = "<phoneticPr fontId=\"1\"/><extLst><ext uri=\"x\"/></extLst>";
    let engine = Engine::new(&[" ph=\"1\"", after]);
    let edit = |parts: &mut Parts| swap(parts, SHEET1, "<v>2</v>", "<v>3</v>");
    weaves(&engine, &book(&row(1, &cells), after), edit, edit);
}

#[test]
fn a_new_text_is_added_behind_the_old_ones() {
    let original = book(&row(1, &format!("{}{}", text("A1", 1), text("B1", 0))), "");
    let edit = |parts: &mut Parts| {
        put(parts, STRINGS, &strings(&["new", "a", "b"]));
        let new = sheet(&row(1, &format!("{}{}", text("A1", 2), text("B1", 0))), "");
        put(parts, SHEET1, &new);
    };
    weaves(&Engine::default(), &original, edit, |parts| {
        swap(parts, SHEET1, &text("B1", 0), &text("B1", 2));
        put(parts, STRINGS, &strings(&["a", "b", "new"]));
    });
}

#[test]
fn texts_in_a_new_order_change_nothing() {
    let original = book(&row(1, &format!("{}{}", text("A1", 1), text("B1", 0))), "");
    let saved = Engine::default().save(&original, |parts| {
        put(parts, STRINGS, &strings(&["b", "a"]));
        let new = sheet(&row(1, &format!("{}{}", text("A1", 0), text("B1", 1))), "");
        put(parts, SHEET1, &new);
    });
    assert_saved(&saved, How::Untouched, &original);
}

#[test]
fn the_first_text_of_a_book_brings_its_list_along() {
    let mut original = book(&row(1, &number("A1", 1)), "");
    original.remove(STRINGS);
    put(&mut original, BOOK_RELS, &rels(&LINKS[..2]));
    let edit = |parts: &mut Parts| {
        put(parts, BOOK_RELS, &rels(LINKS));
        put(parts, STRINGS, &strings(&["new"]));
        swap(parts, SHEET1, &number("A1", 1), &text("A1", 0));
    };
    let saved = Engine::default().save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(text_of(&got, STRINGS).ends_with(&strings(&["new"])));
    let data = text_of(&got, SHEET1);
    assert!(data.contains("t=\"s\"") && data.contains("<v>0</v>"), "{data}");
    assert!(text_of(&got, BOOK_RELS).contains("sharedStrings.xml"));
}

pub fn dated(at: &str, look: u32) -> String {
    format!("<c r=\"{at}\" s=\"{look}\"><v>1</v></c>")
}

#[test]
fn a_new_look_is_added_without_disturbing_the_old_ones() {
    let data = row(1, &format!("{}{}", dated("A1", 0), dated("B1", 0)));
    let original = book(&data, "");
    let engine = Engine::default().turning(FONT, PLAIN_FONT);
    let format = |id: u32| {
        format!("<numFmts count=\"1\"><numFmt numFmtId=\"{id}\" formatCode=\"0.0&quot;x&quot;\"/></numFmts>")
    };
    let bold = "<font><b/></font>";
    let edit = |parts: &mut Parts| {
        let looks = format!("{}{}", look(180, 1), look(0, 0));
        put(
            parts,
            STYLES,
            &stylesheet(&format(180), &format!("{PLAIN_FONT}{bold}"), &looks, ""),
        );
        put(
            parts,
            SHEET1,
            &sheet(&row(1, &format!("{}{}", dated("A1", 1), dated("B1", 0))), ""),
        );
    };
    let saved = engine.save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(text_of(&got, SHEET1).contains(&format!("{}{}", dated("A1", 0), dated("B1", 1))));
    let fonts = format!("{FONT}{bold}");
    let looks = format!("{}{}", look(0, 0), look(164, 1));
    let wanted = stylesheet(&format(164), &fonts, &looks, "")
        .replace("<fonts count=\"1\"", "<fonts count=\"2\"")
        .replace("<cellXfs count=\"1\"", "<cellXfs count=\"2\"");
    assert_eq!(text_of(&got, STYLES), wanted);
}

#[test]
fn a_new_rule_for_a_range_brings_its_look_along() {
    let original = book(&row(1, &number("A1", 1)), "");
    let rule = "<conditionalFormatting sqref=\"A1\"><cfRule type=\"cellIs\" dxfId=\"0\" priority=\"1\" operator=\"equal\"><formula>1</formula></cfRule></conditionalFormatting>";
    let dxfs = "<dxfs count=\"1\"><dxf><font><b/></font></dxf></dxfs>";
    let edit = |parts: &mut Parts| {
        swap(parts, SHEET1, "</sheetData>", &format!("</sheetData>{rule}"));
        put(parts, STYLES, &stylesheet("", FONT, &look(0, 0), dxfs));
    };
    weaves(&Engine::default(), &original, edit, edit);
}

#[test]
fn a_new_row_moves_the_ones_below_with_all_they_hold() {
    let old = |at: u32| {
        format!(
            "<row r=\"{at}\" hidden=\"1\">{}</row>",
            number(&format!("A{at}"), 7)
        )
    };
    let original = book(&format!("{}{}", row(1, &number("A1", 1)), old(2)), "");
    let edit = |parts: &mut Parts| {
        let data = [row(1, &number("A1", 1)), row(2, &number("A2", 5)), old(3)];
        put(parts, SHEET1, &sheet(&data.concat(), ""));
    };
    weaves(&Engine::default(), &original, edit, |parts| {
        edit(parts);
        swap(parts, SHEET1, "<row r=\"2\">", "<row r=\"2\" >");
    });
}

#[test]
fn cells_without_a_place_are_counted_out() {
    let data =
        "<row><c><v>1</v></c><c><v>2</v></c></row><row r=\"5\"><c r=\"Z5\"><v>3</v></c><c><v>4</v></c></row>";
    let told = "<row r=\"1\"><c r=\"A1\"><v>1</v></c><c r=\"B1\"><v>2</v></c></row><row r=\"5\"><c r=\"Z5\"><v>3</v></c><c r=\"AA5\"><v>4</v></c></row>";
    let engine = Engine::default().turning(data, told);
    let edit = |parts: &mut Parts| swap(parts, SHEET1, "<v>4</v>", "<v>5</v>");
    weaves(&engine, &book(data, ""), edit, |parts| {
        put(parts, SHEET1, &sheet(&told.replace("<v>4</v>", "<v>5</v>"), ""));
    });
}

#[test]
fn a_shared_formula_outlives_its_first_cell() {
    let first = "<c r=\"A1\"><f t=\"shared\" ref=\"A1:A3\" si=\"0\">B1*2</f><v>2</v></c>";
    let rest = |at: u32| format!("<c r=\"A{at}\"><f t=\"shared\" si=\"0\"/><v>{at}</v></c>");
    let plain = |at: u32| format!("<c r=\"A{at}\"><f>B{at}*2</f><v>{at}</v></c>");
    let original = book(
        &format!("{}{}{}", row(1, first), row(2, &rest(2)), row(3, &rest(3))),
        "",
    );
    let engine = Engine::default()
        .turning(first, "<c r=\"A1\"><f>B1*2</f><v>2</v></c>")
        .turning(&rest(2), &plain(2))
        .turning(&rest(3), &plain(3));
    let edit = |parts: &mut Parts| swap(parts, SHEET1, "<f>B1*2</f>", "<f>B1*3</f>");
    weaves(&engine, &original, edit, |parts| {
        let data = [
            row(1, "<c r=\"A1\"><f>B1*3</f><v>2</v></c>"),
            row(2, &plain(2)),
            row(3, &plain(3)),
        ];
        put(parts, SHEET1, &sheet(&data.concat(), ""));
    });
}

#[test]
fn a_changed_sheet_drops_the_calculation_order() {
    let mut links = LINKS.to_vec();
    links.push(("rId4", "calcChain", "calcChain.xml"));
    let chain = format!("<calcChain xmlns=\"{S}\"><c r=\"A1\" i=\"1\"/></calcChain>");
    let original = book_with(
        &row(1, &number("A1", 1)),
        "",
        &stylesheet("", FONT, &look(0, 0), ""),
        &links,
        &[("xl/calcChain.xml", &chain)],
    );
    let link = format!("<Relationship Id=\"rId4\" Type=\"{R}/calcChain\" Target=\"calcChain.xml\"/>");
    let engine = Engine::new(&[&link]).dropping("xl/calcChain.xml");
    let saved = engine.save(&original, |parts| swap(parts, SHEET1, "<v>1</v>", "<v>2</v>"));
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(!got.contains_key("xl/calcChain.xml"));
    assert_eq!(text_of(&got, BOOK_RELS), rels(LINKS));
    assert!(!text_of(&got, "[Content_Types].xml").contains("calcChain"));
}

#[test]
fn a_new_sheet_lands_in_the_book_with_the_looks_it_uses() {
    let original = book(&row(1, &number("A1", 1)), "");
    let bold = "<font><b/></font>";
    let edit = |parts: &mut Parts| {
        put(
            parts,
            BOOK,
            &workbook(&[("One", "1", "rId1"), ("Two", "2", "rId9")], ""),
        );
        let mut links = LINKS.to_vec();
        links.push(("rId9", "worksheet", "worksheets/sheet2.xml"));
        put(parts, BOOK_RELS, &rels(&links));
        let looks = format!("{}{}", look(0, 1), look(0, 0));
        put(
            parts,
            STYLES,
            &stylesheet("", &format!("{FONT}{bold}"), &looks, ""),
        );
        put(parts, STRINGS, &strings(&["a", "z"]));
        let cells = "<c r=\"A1\" s=\"0\" t=\"s\"><v>1</v></c>";
        put(parts, "xl/worksheets/sheet2.xml", &sheet(&row(1, cells), ""));
        put(
            parts,
            SHEET1,
            &sheet(&row(1, "<c r=\"A1\" s=\"1\"><v>1</v></c>"), ""),
        );
    };
    let saved = Engine::default().save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    let new = text_of(&got, "xl/worksheets/sheet2.xml");
    assert!(new.contains("<c r=\"A1\" s=\"1\" t=\"s\"><v>2</v></c>"), "{new}");
    let texts = strings(&["a", "b", "z"]).replace("<t>b</t>", "<t/>");
    assert_eq!(text_of(&got, STRINGS), texts);
    assert_eq!(
        text_of(&got, BOOK),
        workbook(&[("One", "1", "rId1"), ("Two", "2", "rId9")], "")
    );
}

#[test]
fn a_removed_sheet_takes_only_its_own_part_along() {
    let second = sheet(&row(1, &number("A1", 9)), "");
    let mut links = LINKS.to_vec();
    links.push(("rId4", "worksheet", "worksheets/sheet2.xml"));
    let mut original = book_with(
        &row(1, &number("A1", 1)),
        "",
        &stylesheet("", FONT, &look(0, 0), ""),
        &links,
        &[("xl/worksheets/sheet2.xml", &second)],
    );
    put(
        &mut original,
        BOOK,
        &workbook(&[("One", "1", "rId1"), ("Two", "2", "rId4")], ""),
    );
    let edit = |parts: &mut Parts| {
        put(parts, BOOK, &workbook(&[("Two", "2", "rId1")], ""));
        put(parts, BOOK_RELS, &rels(LINKS));
        put(parts, SHEET1, &second);
        parts.remove("xl/worksheets/sheet2.xml");
    };
    let saved = Engine::default().save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(!got.contains_key(SHEET1));
    assert_eq!(text_of(&got, "xl/worksheets/sheet2.xml"), second);
    assert_eq!(text_of(&got, BOOK), workbook(&[("Two", "2", "rId4")], ""));
}

#[test]
fn a_new_name_joins_the_old_ones() {
    let name = |n: &str| format!("<definedName name=\"{n}\">One!$A$1</definedName>");
    let mut original = book(&row(1, &number("A1", 1)), "");
    let names = format!(
        "<definedNames>{}</definedNames><calcPr calcId=\"1\"/>",
        name("old")
    );
    put(&mut original, BOOK, &workbook(&[("One", "1", "rId1")], &names));
    let engine = Engine::new(&["<calcPr calcId=\"1\"/>"]);
    let edit = |parts: &mut Parts| {
        swap(
            parts,
            BOOK,
            &name("old"),
            &format!("{}{}", name("new"), name("old")),
        );
    };
    weaves(&engine, &original, edit, edit);
}

#[test]
fn a_changed_choice_list_drops_its_newer_twin_and_says_so() {
    let list = |at: &str| {
        format!("<dataValidations count=\"1\"><dataValidation type=\"list\" sqref=\"{at}\"><formula1>1</formula1></dataValidation></dataValidations>")
    };
    let newer = "<extLst><ext uri=\"v\"><dataValidations count=\"1\"><dataValidation type=\"list\"/></dataValidations></ext></extLst>";
    let original = book(&row(1, &number("A1", 1)), &format!("{}{newer}", list("A1")));
    let engine = Engine::new(&[newer]);
    let saved = engine.save(&original, |parts| {
        swap(parts, SHEET1, "sqref=\"A1\"", "sqref=\"A1:A2\"");
    });
    let mut wanted = original;
    put(
        &mut wanted,
        SHEET1,
        &sheet(&row(1, &number("A1", 1)), &list("A1:A2")),
    );
    assert_saved(&saved, How::Woven, &wanted);
    assert_eq!(lost(&saved), vec![(Kind::Validations, 1)]);
}

#[test]
fn a_known_format_and_font_are_used_again() {
    let format =
        |id: u32| format!("<numFmts count=\"1\"><numFmt numFmtId=\"{id}\" formatCode=\"0.0\"/></numFmts>");
    let bold = "<font><b/></font>";
    let data = format!("{}{}", dated("A1", 0), dated("B1", 0));
    let own = stylesheet(&format(170), &format!("{FONT}{bold}"), &look(0, 0), "");
    let original = book_with(&row(1, &data), "", &own, LINKS, &[]);
    let edit = |parts: &mut Parts| {
        let looks = format!("{}{}{}", look(0, 0), look(164, 1), look(9, 1));
        put(
            parts,
            STYLES,
            &stylesheet(&format(164), &format!("{FONT}{bold}"), &looks, ""),
        );
        put(
            parts,
            SHEET1,
            &sheet(&row(1, &format!("{}{}", dated("A1", 1), dated("B1", 2))), ""),
        );
    };
    weaves(&Engine::default(), &original, edit, |parts| {
        edit(parts);
        let looks = format!("{}{}{}", look(0, 0), look(170, 1), look(9, 1));
        let own = stylesheet(&format(170), &format!("{FONT}{bold}"), &looks, "");
        put(
            parts,
            STYLES,
            &own.replace("<cellXfs count=\"1\"", "<cellXfs count=\"3\""),
        );
    });
}

#[test]
fn two_new_looks_with_one_new_font_add_it_once() {
    let data = format!("{}{}{}", dated("A1", 0), dated("B1", 0), dated("C1", 0));
    let original = book(&row(1, &data), "");
    let bold = "<font><b/></font>";
    let codes = "<numFmts count=\"2\"><numFmt numFmtId=\"164\" formatCode=\"0.0\"/><numFmt numFmtId=\"165\" formatCode=\"0.00\"/></numFmts>";
    let edit = |parts: &mut Parts| {
        let looks = [look(0, 0), look(164, 1), look(165, 1), look(164, 1)].concat();
        put(
            parts,
            STYLES,
            &stylesheet(codes, &format!("{FONT}{bold}"), &looks, ""),
        );
        let cells = format!("{}{}{}", dated("A1", 1), dated("B1", 2), dated("C1", 3));
        put(parts, SHEET1, &sheet(&row(1, &cells), ""));
    };
    let saved = Engine::default().save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    let looks = [look(0, 0), look(164, 1), look(165, 1)].concat();
    let wanted = stylesheet(codes, &format!("{FONT}{bold}"), &looks, "")
        .replace("<fonts count=\"1\"", "<fonts count=\"2\"")
        .replace("<cellXfs count=\"1\"", "<cellXfs count=\"3\"");
    assert_eq!(text_of(&got, STYLES), wanted);
    let cells = format!("{}{}{}", dated("A1", 1), dated("B1", 2), dated("C1", 1));
    assert_eq!(text_of(&got, SHEET1), sheet(&row(1, &cells), ""));
}

#[test]
fn a_new_named_style_comes_with_its_look() {
    let original = book(&row(1, &dated("A1", 0)), "");
    let named = "<cellStyle name=\"Good\" xfId=\"1\" builtinId=\"26\"/>";
    let base = "<xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\"/>";
    let good = look(0, 1).replace("xfId=\"0\"", "xfId=\"1\"");
    let edit = |parts: &mut Parts| {
        let looks = format!("{}{good}", look(0, 0));
        let all = stylesheet("", &format!("{FONT}<font><b/></font>"), &looks, "")
            .replace("</cellStyleXfs>", &format!("{base}</cellStyleXfs>"))
            .replace("</cellStyles>", &format!("{named}</cellStyles>"));
        put(parts, STYLES, &all);
        put(parts, SHEET1, &sheet(&row(1, &dated("A1", 1)), ""));
    };
    weaves(&Engine::default(), &original, edit, |parts| {
        edit(parts);
        let mut all = text_of(parts, STYLES).to_owned();
        for section in ["fonts", "cellStyleXfs", "cellXfs", "cellStyles"] {
            all = all.replace(
                &format!("<{section} count=\"1\""),
                &format!("<{section} count=\"2\""),
            );
        }
        put(parts, STYLES, &all);
    });
}

#[test]
fn a_book_without_looks_gets_the_plain_one_first() {
    let original = book_with(
        &row(1, &number("A1", 1)),
        "",
        &format!("<styleSheet xmlns=\"{S}\"><cellXfs/></styleSheet>"),
        LINKS,
        &[],
    );
    let looks = |all: &str| {
        format!("<styleSheet xmlns=\"{S}\"><fonts count=\"2\"><font/><font><b/></font></fonts><cellXfs count=\"2\">{all}</cellXfs></styleSheet>")
    };
    let (plain, bold) = ("<xf fontId=\"0\"/>", "<xf fontId=\"1\"/>");
    let edit = |parts: &mut Parts| {
        put(parts, STYLES, &looks(&format!("{plain}{bold}")));
        put(parts, SHEET1, &sheet(&row(1, &dated("A1", 1)), ""));
    };
    let saved = Engine::default().save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, STYLES), looks(&format!("{plain}{bold}")));
    assert!(text_of(&got, SHEET1).contains("s=\"1\""));
}

#[test]
fn an_empty_text_list_is_opened_for_the_first_text() {
    let mut original = book(&row(1, &number("A1", 1)), "");
    put(
        &mut original,
        STRINGS,
        &format!("<sst xmlns=\"{S}\" count=\"0\"/>"),
    );
    let edit = |parts: &mut Parts| {
        put(parts, STRINGS, &strings(&["new"]));
        swap(parts, SHEET1, &number("A1", 1), &text("A1", 0));
    };
    let saved = Engine::default().save(&original, edit);
    let wanted = format!("<sst xmlns=\"{S}\" count=\"1\"><si><t>new</t></si></sst>");
    assert_eq!(text_of(&unzip(&saved.bytes), STRINGS), wanted);
}

#[test]
fn a_new_result_leaves_the_formula_as_it_was_written() {
    let old =
        "<c r=\"A1\" cm=\"1\"><f ca=\"1\" odd=\"1\">NOW()</f><v>1</v><extLst><ext uri=\"x\"/></extLst></c>";
    let told = "<c r=\"A1\"><f ca=\"1\">NOW()</f><v>1</v></c>";
    let original = book(&row(1, &format!("{old}{}", number("B1", 1))), "");
    let engine = Engine::default()
        .turning(old, told)
        .turning(&old.replace("<v>1", "<v>2"), &told.replace("<v>1", "<v>2"));
    let edit = |parts: &mut Parts| {
        let new = format!("{}{}", told.replace("<v>1", "<v>2"), number("B1", 3));
        put(parts, SHEET1, &sheet(&row(1, &new), ""));
    };
    weaves(&engine, &original, edit, |parts| {
        let new = format!("{}{}", old.replace("<v>1", "<v>2"), number("B1", 3));
        put(parts, SHEET1, &sheet(&row(1, &new), ""));
    });
}

#[test]
fn a_formula_that_starts_or_stops_spilling_says_so() {
    let plain = "<c r=\"A1\"><f>B1</f><v>1</v></c>";
    let spilling = "<c r=\"A1\" cm=\"1\"><f t=\"array\" ref=\"A1:A2\">B1:B2</f><v>1</v></c>";
    for (old, new) in [(plain, spilling), (spilling, plain)] {
        let original = book(&row(1, old), "");
        let edit = |parts: &mut Parts| put(parts, SHEET1, &sheet(&row(1, new), ""));
        let saved = Engine::default().save(&original, edit);
        assert_eq!(saved.how, How::Woven);
        let data = text_of(&unzip(&saved.bytes), SHEET1).to_owned();
        assert_eq!(data.contains("cm=\"1\""), new == spilling, "{data}");
    }
}

#[test]
fn one_changed_rule_of_a_group_leaves_the_others() {
    let rule = |at: u32, value: u32| {
        format!("<cfRule type=\"cellIs\" priority=\"{at}\" operator=\"equal\"><formula>{value}</formula></cfRule>")
    };
    let group =
        |inside: &str| format!("<conditionalFormatting sqref=\"A1\">{inside}</conditionalFormatting>");
    let odd = |xml: String| xml.replacen("<cfRule ", "<cfRule odd=\"1\" ", 1);
    let both = group(&format!("{}{}", odd(rule(1, 7)), odd(rule(2, 8))));
    let told = |value: u32| format!("{}{}", group(&rule(1, 7)), group(&rule(2, value)));
    let original = book(&row(1, &number("A1", 1)), &both);
    let engine = Engine::default()
        .turning(&both, &told(8))
        .turning(" odd=\"1\"", "");
    let edit = |parts: &mut Parts| swap(parts, SHEET1, "<formula>8<", "<formula>9<");
    weaves(&engine, &original, edit, |parts| {
        let new = format!("{}{}", group(&odd(rule(1, 7))), group(&odd(rule(2, 9))));
        put(parts, SHEET1, &sheet(&row(1, &number("A1", 1)), &new));
    });
}

const XDR: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";

fn anchor(kind: &str, from: u32, to: Option<u32>, inside: &str) -> String {
    let corner = |name: &str, at: u32| {
        format!("<xdr:{name}><xdr:col>{at}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>{at}</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:{name}>")
    };
    let end = to.map(|at| corner("to", at)).unwrap_or_default();
    format!(
        "<xdr:{kind}>{}{end}{inside}<xdr:clientData/></xdr:{kind}>",
        corner("from", from)
    )
}

fn drawn(name: &str, id: u32) -> String {
    format!("<xdr:sp><xdr:nvSpPr><xdr:cNvPr id=\"{id}\" name=\"{name}\"/></xdr:nvSpPr><xdr:spPr/></xdr:sp>")
}

fn drawings(all: &str) -> String {
    format!("<xdr:wsDr xmlns:xdr=\"{XDR}\">{all}</xdr:wsDr>")
}

pub const DRAWING: &str = "xl/drawings/drawing1.xml";

fn with_drawing(all: &str) -> Parts {
    let mut parts = book(&row(1, &number("A1", 1)), "<drawing r:id=\"rId1\"/>");
    let link = rels(&[("rId1", "drawing", "../drawings/drawing1.xml")]);
    put(&mut parts, "xl/worksheets/_rels/sheet1.xml.rels", &link);
    put(&mut parts, DRAWING, &drawings(all));
    parts
}

#[test]
fn a_moved_drawing_keeps_its_own_kind_of_anchor() {
    let odd = drawn("Box", 7).replace("<xdr:spPr/>", "<xdr:spPr odd=\"1\"/>");
    let ours = |at: u32| anchor("twoCellAnchor", at, Some(at + 2), &odd);
    let other = anchor("oneCellAnchor", 9, None, &drawn("Other", 8));
    let original = with_drawing(&format!("{}{other}", ours(1)));
    let engine = Engine::new(&[" odd=\"1\""])
        .turning("id=\"7\"", "id=\"2\"")
        .turning("id=\"8\"", "id=\"3\"");
    let edit = |parts: &mut Parts| {
        let new = format!(
            "{}{}",
            anchor("twoCellAnchor", 4, Some(6), &drawn("Box", 2)),
            other.replace("id=\"8\"", "id=\"3\"")
        );
        put(parts, DRAWING, &drawings(&new));
    };
    weaves(&engine, &original, edit, |parts| {
        put(parts, DRAWING, &drawings(&format!("{}{other}", ours(4))));
    });
}

#[test]
fn an_anchor_the_engine_rewrites_is_moved_or_replaced_as_a_whole() {
    let odd = drawn("Box", 7).replace("<xdr:spPr/>", "<xdr:spPr odd=\"1\"/>");
    let one = |at: u32, shape: &str| anchor("oneCellAnchor", at, None, shape);
    let two = |at: u32, size: u32, shape: &str| anchor("twoCellAnchor", at, Some(at + size), shape);
    let original = with_drawing(&one(1, &odd));
    let mut engine = Engine::new(&[" odd=\"1\""]);
    for at in [1, 4] {
        engine = engine.turning(&one(at, &drawn("Box", 7)), &two(at, 2, &drawn("Box", 7)));
    }
    let moved = |parts: &mut Parts| put(parts, DRAWING, &drawings(&two(4, 2, &drawn("Box", 7))));
    weaves(&engine, &original, moved, |parts| {
        put(parts, DRAWING, &drawings(&one(4, &odd)));
    });
    let grown = |parts: &mut Parts| put(parts, DRAWING, &drawings(&two(1, 3, &drawn("Box", 7))));
    let saved = engine.save(&original, grown);
    assert_eq!(saved.how, How::Woven);
    let text = text_of(&unzip(&saved.bytes), DRAWING).to_owned();
    assert!(
        text.contains("<xdr:twoCellAnchor>") && !text.contains("oneCellAnchor"),
        "{text}"
    );
}

#[test]
fn a_deleted_drawing_leaves_the_others_of_another_kind() {
    let odd = |name: &str, id: u32| drawn(name, id).replace("<xdr:spPr/>", "<xdr:spPr odd=\"1\"/>");
    let picture = "<xdr:pic><xdr:nvPicPr><xdr:cNvPr id=\"9\" name=\"Photo\"/></xdr:nvPicPr><xdr:spPr odd=\"1\"/></xdr:pic>";
    let at = |i: u32, inside: &str| anchor("twoCellAnchor", i, Some(i + 1), inside);
    let (a, b, c) = (at(1, &odd("One", 7)), at(2, picture), at(3, &odd("Two", 8)));
    let original = with_drawing(&format!("{a}{b}{c}"));
    let engine = Engine::new(&[" odd=\"1\""]);
    let gone = a.replace(" odd=\"1\"", "");
    weaves(
        &engine,
        &original,
        |parts| swap(parts, DRAWING, &gone, ""),
        |parts| swap(parts, DRAWING, &a, ""),
    );
}

#[test]
fn a_new_threaded_comment_brings_its_author_along() {
    let person = |name: &str, id: &str| format!("<person displayName=\"{name}\" id=\"{{{id}}}\"/>");
    let people = |all: &str| format!("<personList xmlns=\"urn:t\">{all}</personList>");
    let comment = |id: &str| {
        format!("<threadedComments xmlns=\"urn:t\"><threadedComment ref=\"A1\" personId=\"{{{id}}}\"><text>hi</text></threadedComment></threadedComments>")
    };
    let (one, two) = (
        "00000000-0000-0000-0000-000000000001",
        "00000000-0000-0000-0000-000000000002",
    );
    let sheet_rels = "xl/worksheets/_rels/sheet1.xml.rels";
    let threads = "xl/threadedComments/threadedComment1.xml";
    let list = "xl/persons/person.xml";
    let edit = |all: String, id: &'static str| {
        move |parts: &mut Parts| {
            let mut links = LINKS.to_vec();
            links.push(("rId7", "person", "persons/person.xml"));
            put(parts, BOOK_RELS, &rels(&links));
            put(parts, list, &people(&all));
            put(
                parts,
                sheet_rels,
                &rels(&[(
                    "rId1",
                    "threadedComment",
                    "../threadedComments/threadedComment1.xml",
                )]),
            );
            put(parts, threads, &comment(id));
        }
    };
    let bare = book(&row(1, &number("A1", 1)), "");
    let saved = Engine::default().save(&bare, edit(person("Me", one), one));
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, list), people(&person("Me", one)));
    assert_eq!(text_of(&got, threads), comment(one));

    let mut known = bare;
    let mut links = LINKS.to_vec();
    links.push(("rId7", "person", "persons/person.xml"));
    put(&mut known, BOOK_RELS, &rels(&links));
    put(&mut known, list, &people(&person("Ann", one)));
    let saved = Engine::default().save(
        &known,
        edit(format!("{}{}", person("Me", one), person("Ann", two)), one),
    );
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(
        text_of(&got, list),
        people(&format!("{}{}", person("Me", two), person("Ann", one)))
    );
    assert_eq!(text_of(&got, threads), comment(two));
}

#[test]
fn moved_formulas_leave_one_first_cell_to_a_group() {
    let (first, next) = (
        "<f t=\"shared\" ref=\"B1:B3\" si=\"0\">$A$1*2</f>",
        "<f t=\"shared\" si=\"0\"/>",
    );
    let plain = "<f>$A$1*2</f>";
    let data = |column: &str, all: [&str; 3]| -> String {
        let cells = (1..)
            .zip(all)
            .map(|(at, f)| row(at, &format!("<c r=\"{column}{at}\">{f}</c>")));
        cells.collect()
    };
    let engine = Engine::default().turning(first, plain).turning(next, plain);
    let saved = engine.save(&book(&data("B", [first, next, next]), ""), |parts| {
        put(parts, SHEET1, &sheet(&data("C", [plain; 3]), ""));
    });
    let got = unzip(&saved.bytes);
    assert!(text_of(&got, SHEET1).matches("ref=\"B1:B3\"").count() <= 1);
    assert_eq!(saved.how, How::Woven);
}

fn table(id: u32, name: &str) -> String {
    format!("<table xmlns=\"{S}\" id=\"{id}\" name=\"{name}\" displayName=\"{name}\" ref=\"A1:A2\"/>")
}

fn with_tables(all: &[(&str, &str, u32)]) -> Parts {
    let uses = all
        .iter()
        .map(|(rel, ..)| format!("<tablePart r:id=\"{rel}\"/>"))
        .collect::<Vec<_>>()
        .concat();
    let mut parts = book(
        &row(1, &number("A1", 1)),
        &format!("<tableParts>{uses}</tableParts>"),
    );
    let files: Vec<String> = (1..=all.len())
        .map(|i| format!("../tables/table{i}.xml"))
        .collect();
    let links: Vec<_> = all
        .iter()
        .zip(&files)
        .map(|((rel, ..), file)| (*rel, "table", file.as_str()))
        .collect();
    put(&mut parts, "xl/worksheets/_rels/sheet1.xml.rels", &rels(&links));
    for (file, (_, name, id)) in files.iter().zip(all) {
        put(&mut parts, &file.replace("..", "xl"), &table(*id, name));
    }
    parts
}

#[test]
fn a_new_table_gets_a_number_no_other_has() {
    let engine = Engine::default().turning(" id=\"2\" name=\"Old\"", " id=\"1\" name=\"Old\"");
    let original = with_tables(&[("rId1", "Old", 2)]);
    let edited = with_tables(&[("rId1", "Old", 1), ("rId2", "New", 2)]);
    let saved = engine.save(&original, |parts| *parts = edited.clone());
    let got = unzip(&saved.bytes);
    assert_eq!(text_of(&got, "xl/tables/table1.xml"), table(2, "Old"));
    assert_eq!(text_of(&got, "xl/tables/table2.xml"), table(3, "New"));
}

#[test]
fn a_look_that_changes_its_place_reaches_sheets_with_the_same_bytes() {
    let bold = "<font><b/></font>";
    let data = |at: u32| row(1, &format!("{}{}", dated("A1", 0), dated("B1", at)));
    let styles = |second: u32| {
        let looks = [look(0, 0), look(0, second)].concat();
        stylesheet("", &format!("{FONT}{bold}"), &looks, "")
    };
    let original = book_with(&data(1), "", &styles(0), LINKS, &[]);
    let saved = Engine::default().save(&original, |parts| {
        put(parts, STYLES, &styles(1));
        put(parts, STRINGS, &strings(&["b", "a"]));
    });
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(
        text_of(&got, SHEET1).contains(&dated("B1", 2)),
        "{}",
        text_of(&got, SHEET1)
    );
    assert!(text_of(&got, STYLES).contains(&[look(0, 0), look(0, 0), look(0, 1)].concat()));
}

#[test]
fn a_cell_that_loses_its_look_loses_only_that() {
    let own = |look: &str, more: &str| format!("<c r=\"A1\"{look}{more}><v>1</v></c>");
    let (vm, two) = (" vm=\"3\"", " s=\"1\"");
    let styles = stylesheet("", FONT, &[look(0, 0), look(9, 0)].concat(), "");
    let original = book_with(&row(1, &own(two, vm)), "", &styles, LINKS, &[]);
    weaves(
        &Engine::new(&[vm]),
        &original,
        |parts| swap(parts, SHEET1, two, ""),
        |parts| swap(parts, SHEET1, two, " "),
    );
}

#[test]
fn a_look_the_engine_never_writes_stays() {
    let zero = " s=\"0\"";
    let cell = format!("<c r=\"A1\"{zero}><v>1</v></c>");
    let engine = Engine::new(&[zero]);
    let saved = engine.save(&book(&row(1, &cell), ""), |parts| {
        swap(parts, SHEET1, "<v>1</v>", "<v>2</v>");
    });
    assert!(text_of(&unzip(&saved.bytes), SHEET1).contains(zero));
}

#[test]
fn a_spilling_formula_keeps_its_own_mark() {
    let cell = |mark: u32, formula: &str| {
        format!("<c r=\"A1\" cm=\"{mark}\"><f t=\"array\" ref=\"A1:A2\">{formula}</f><v>1</v></c>")
    };
    let engine = Engine::default().turning(" cm=\"2\"", " cm=\"1\"");
    let edit = |parts: &mut Parts| swap(parts, SHEET1, ">B1<", ">C1<");
    weaves(&engine, &book(&row(1, &cell(2, "B1")), ""), edit, edit);
}

#[test]
fn only_a_group_whose_first_formula_changes_is_written_out() {
    let group = |at: u32, si: u32| {
        let next = at + 1;
        let (first, second) = (
            format!("<c r=\"A{at}\"><f t=\"shared\" ref=\"A{at}:A{next}\" si=\"{si}\">B{at}</f></c>"),
            format!("<c r=\"A{next}\"><f t=\"shared\" si=\"{si}\"/></c>"),
        );
        (row(at, &first), row(next, &second))
    };
    let plain = |at: u32, formula: &str| row(at, &format!("<c r=\"A{at}\"><f>{formula}</f></c>"));
    let ((one, two), (three, four)) = (group(1, 0), group(3, 1));
    let engine = Engine::default()
        .turning(&one, &plain(1, "B1"))
        .turning(&two, &plain(2, "B2"))
        .turning(&three, &plain(3, "B3"))
        .turning(&four, &plain(4, "B4"));
    let original = book(&[&*one, &two, &three, &four].concat(), "");
    let edited = |at: u32, wish: [&str; 4]| {
        let edit = |parts: &mut Parts| {
            swap(parts, SHEET1, &plain(at, &format!("B{at}")), &plain(at, "C9"));
        };
        weaves(&engine, &original, edit, |parts| {
            put(parts, SHEET1, &sheet(&wish.concat(), ""));
        });
    };
    edited(1, [&plain(1, "C9"), &plain(2, "B2"), &three, &four]);
    edited(4, [&one, &two, &three, &plain(4, "C9")]);
}

#[test]
fn a_text_list_only_the_engine_writes_holds_just_the_new_texts() {
    let mut original = book(&row(1, &number("A1", 1)), "");
    original.remove(STRINGS);
    put(&mut original, BOOK_RELS, &rels(&LINKS[..2]));
    let engine = Engine::default().adding(BOOK, "sharedStrings", &strings(&["a"]));
    let saved = engine.save(&original, |parts| {
        put(parts, STRINGS, &strings(&["a", "new"]));
        swap(parts, SHEET1, &number("A1", 1), &text("A1", 1));
    });
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(text_of(&got, SHEET1).contains("<v>0</v>"));
    assert!(text_of(&got, STRINGS).ends_with(&strings(&["new"])));
}

#[test]
fn a_row_with_a_new_cell_no_longer_says_how_far_it_reaches() {
    let row = |cells: &str, spans: &str| format!("<row r=\"1\"{spans}>{cells}</row>");
    let spans = " spans=\"1:1\"";
    let (one, two) = (number("A1", 1), number("B1", 2));
    let edit = |parts: &mut Parts| swap(parts, SHEET1, &one, &format!("{one}{two}"));
    let original = book(&row(&one, spans), "");
    weaves(&Engine::new(&[spans]), &original, edit, |parts| {
        put(parts, SHEET1, &sheet(&row(&format!("{one}{two}"), " "), ""));
    });
}

#[test]
fn a_new_row_without_cells_that_the_engine_forgets_costs_nothing() {
    let empty = "<row r=\"2\" ht=\"16.5\"/>";
    let (extra, rewritten) = ("<phoneticPr fontId=\"1\"/>", "<phoneticPr fontId=\"01\"/>");
    let engine = Engine::new(&[empty]).turning("<phoneticPr fontId=\"", "<phoneticPr fontId=\"0");
    let original = book(&row(1, &number("A1", 1)), extra);
    let data = |last: &str| {
        sheet(
            &format!("{}{empty}{}", row(1, &number("A1", 1)), row(3, last)),
            extra,
        )
    };
    let edited = data(&number("A3", 3)).replace(extra, rewritten);
    weaves(
        &engine,
        &original,
        |parts| put(parts, SHEET1, &edited),
        |parts| put(parts, SHEET1, &data(&number("A3", 3))),
    );
}
