// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use crate::sheets::{
    book, book_with, dated, look, number, row, sheet, stylesheet, BOOK_RELS, FONT, LINKS, SHEET1, STYLES,
};
use keep::{How, Kind, Saved};

const STRINGS: &str = "xl/sharedStrings.xml";

fn formats(all: &[(u64, &str)]) -> String {
    let own = |(id, code): &(u64, &str)| format!("<numFmt numFmtId=\"{id}\" formatCode=\"{code}\"/>");
    let all: String = all.iter().map(own).collect();
    format!("<numFmts>{all}</numFmts>")
}

fn with_looks(styles: &str) -> Parts {
    book_with(&row(1, &dated("A1", 0)), "", styles, LINKS, &[])
}

fn relooked(original: &str, edited: &str) -> (Saved, String, String) {
    let saved = Engine::default().save(&with_looks(original), |parts| {
        put(parts, STYLES, edited);
        put(parts, SHEET1, &sheet(&row(1, &dated("A1", 1)), ""));
    });
    let got = unzip(&saved.bytes);
    let (styles, cells) = (text_of(&got, STYLES), text_of(&got, SHEET1));
    let (styles, cells) = (styles.to_string(), cells.to_string());
    (saved, styles, cells)
}

#[test]
fn a_font_of_another_size_is_another_font() {
    let large = "<font><sz val=\"20\"/><color theme=\"1\"/></font>";
    let edited = stylesheet(
        "",
        &format!("{FONT}{large}"),
        &format!("{}{}", look(0, 0), look(0, 1)),
        "",
    );
    let (saved, styles, _) = relooked(&stylesheet("", FONT, &look(0, 0), ""), &edited);
    assert_eq!(saved.how, How::Woven);
    assert!(styles.contains(&format!("{FONT}{large}")), "{styles}");
}

#[test]
fn a_new_number_format_gets_the_next_free_number() {
    let wanted = |old: u64, next: u64| {
        let original = stylesheet(&formats(&[(old, "0.0")]), FONT, &look(0, 0), "");
        let edited = stylesheet(
            &formats(&[(old, "0.0"), (164, "0.00")]),
            FONT,
            &format!("{}{}", look(0, 0), look(164, 0)),
            "",
        );
        let (saved, styles, _) = relooked(&original, &edited);
        assert_eq!(saved.how, How::Woven);
        let new = format!("numFmtId=\"{next}\" formatCode=\"0.00\"");
        assert!(styles.contains(&new), "{styles}");
    };
    wanted(164 + 6, 171);
    wanted(100, 164);
    wanted(u64::from(u32::MAX), 164);
}

#[test]
fn looks_that_differ_only_in_a_number_format_or_a_style_are_two() {
    let two = |first: &str, second: &str| format!("{first}{second}");
    let codes = formats(&[(170, "0.0"), (171, "0.00")]);
    let numbers = stylesheet(&codes, FONT, &two(&look(170, 0), &look(171, 0)), "");
    let styled = two(&look(0, 0), &look(0, 0).replace("xfId=\"0\"", "xfId=\"1\""));
    let names = "<cellStyle name=\"Good\" xfId=\"1\"/></cellStyles>";
    let styles = stylesheet("", FONT, &styled, "").replace("</cellStyles>", names);
    for styles in [numbers, styles] {
        let edit = |parts: &mut Parts| put(parts, SHEET1, &sheet(&row(1, &dated("A1", 1)), ""));
        weaves(&Engine::default(), &with_looks(&styles), edit, edit);
    }
}

fn ruled(number: u64) -> String {
    let own = format!("<dxf><numFmt numFmtId=\"{number}\" formatCode=\"0.0\"/></dxf>");
    format!("<dxfs count=\"1\">{own}</dxfs>")
}

const RULE: &str =
    "<conditionalFormatting sqref=\"A1\"><cfRule dxfId=\"0\" priority=\"1\"/></conditionalFormatting>";

#[test]
fn a_rule_look_with_another_number_for_its_format_is_the_same() {
    let styles = |number: u64| stylesheet("", FONT, &look(0, 0), &ruled(number));
    let original = with_looks(&styles(180));
    let engine = Engine::default().turning(&ruled(180), &ruled(164));
    let edit = |parts: &mut Parts| swap(parts, SHEET1, "</sheetData>", &format!("</sheetData>{RULE}"));
    weaves(&engine, &original, edit, edit);
}

#[test]
fn a_new_look_like_one_the_engine_cannot_tell_from_another_is_named() {
    let secret = "<protection locked=\"0\"/>";
    let open = look(0, 0).replace("/>", &format!(">{secret}</xf>"));
    let bold = "<font><b/></font>";
    let looks = [look(0, 0), open, look(0, 1)].concat();
    let styles = stylesheet("", &format!("{FONT}{bold}"), &looks, "");
    let data = |looks: [u32; 3]| {
        let cells = ["A1", "B1", "C1"].iter().zip(looks);
        row(1, &cells.map(|(at, look)| dated(at, look)).collect::<String>())
    };
    let original = book_with(&data([0, 1, 2]), "", &styles, LINKS, &[]);
    let saved = |looks: [u32; 3]| {
        let edit = |parts: &mut Parts| put(parts, SHEET1, &sheet(&data(looks), ""));
        lost(&Engine::new(&[secret]).save(&original, edit))
    };
    assert_eq!(saved([0, 1, 0]), vec![(Kind::Formatting, 1)]);
    assert_eq!(saved([2, 1, 2]), vec![]);
}

#[test]
fn a_first_text_brings_the_prefix_it_uses() {
    let mut original = book(&row(1, &number("A1", 1)), "");
    original.remove(STRINGS);
    put(&mut original, BOOK_RELS, &rels(&LINKS[..2]));
    let list = format!("<x:sst xmlns:x=\"{S}\"><x:si><x:t xml:space=\"preserve\"> a</x:t></x:si></x:sst>");
    let saved = Engine::default().save(&original, |parts| {
        put(parts, BOOK_RELS, &rels(LINKS));
        put(parts, STRINGS, &list);
        swap(parts, SHEET1, "<c r=\"A1\">", "<c r=\"A1\" t=\"s\">");
        swap(parts, SHEET1, "<v>1</v>", "<v>0</v>");
    });
    assert_eq!(saved.how, How::Woven);
    let got = unzip(&saved.bytes);
    let item = format!("<x:si xmlns:x=\"{S}\"><x:t xml:space=\"preserve\"> a</x:t></x:si>");
    assert!(text_of(&got, STRINGS).contains(&item));
}

#[test]
fn a_look_no_cell_uses_any_more_is_found_again() {
    let bold = "<font><b/></font>";
    let looks = format!("{}{}", look(0, 0), look(0, 1));
    let original = stylesheet("", &format!("{FONT}{bold}"), &looks, "");
    let (saved, styles, cells) = relooked(&original, &original);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(styles, original);
    assert!(cells.contains(&dated("A1", 1)), "{cells}");
}

fn restyled(ours: &str, theirs: &str) -> String {
    let named = |styles: &str| {
        let plain = stylesheet("", FONT, &look(0, 0), "");
        plain.replace("<cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/>", styles)
    };
    let bold = format!("{FONT}<font><b/></font>");
    let looks = format!("{}{}", look(0, 0), look(0, 1));
    let edited = named(theirs).replace(FONT, &bold).replace(&look(0, 0), &looks);
    let (saved, styles, _) = relooked(&named(ours), &edited);
    assert_eq!(saved.how, How::Woven);
    styles
}

#[test]
fn a_new_look_uses_the_default_style_under_its_own_name() {
    let own = "<cellStyle name=\"Vanlig\" xfId=\"0\" builtinId=\"0\"/>";
    let styles = restyled(own, "<cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/>");
    assert!(
        styles.contains(&format!("<cellStyles count=\"1\">{own}</cellStyles>")),
        "{styles}"
    );
}

#[test]
fn a_new_look_tells_styles_of_the_same_number_apart_by_name() {
    let style = |name: &str, xf: u32| format!("<cellStyle name=\"{name}\" xfId=\"{xf}\" builtinId=\"53\"/>");
    let own = format!("{}{}", style("Head", 7), style("Text", 4));
    let styles = restyled(&own, &style("Text", 0));
    assert!(styles.contains(&format!("{own}</cellStyles>")), "{styles}");
    let new = look(0, 1).replace("xfId=\"0\"", "xfId=\"4\"");
    assert!(styles.contains(&new), "{styles}");
}

#[test]
fn a_new_look_tells_the_levels_of_a_style_apart() {
    let style = |level: u32, xf: u32| {
        format!("<cellStyle name=\"Level {level}\" xfId=\"{xf}\" builtinId=\"1\" iLevel=\"{level}\"/>")
    };
    let styles = restyled(&style(0, 0), &style(1, 0));
    assert!(styles.contains(&style(1, 0)), "{styles}");
}
