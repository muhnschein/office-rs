// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use crate::sheets::*;
use keep::{How, Kind};

pub const CHART: &str = "xl/charts/chart1.xml";
const CHART_RELS: &str = "xl/charts/_rels/chart1.xml.rels";
const COLORS: &str = "xl/charts/colors1.xml";
pub const C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";

pub fn chart(looks: &str, title: &str, places: (&str, &str)) -> String {
    let (name, values) = places;
    format!(
        "<c:chartSpace xmlns:c=\"{C}\" xmlns:a=\"{A}\"><c:chart>{title}<c:plotArea><c:barChart>\
         <c:ser><c:tx><c:strRef><c:f>{name}</c:f></c:strRef></c:tx>{looks}\
         <c:val><c:numRef><c:f>{values}</c:f></c:numRef></c:val></c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"
    )
}

pub fn title(words: &str) -> String {
    format!("<c:title><c:tx><c:rich><a:p><a:r><a:t>{words}</a:t></a:r></a:p></c:rich></c:tx></c:title>")
}

const LOOKS: &str = "<c:spPr><a:gradFill/></c:spPr>";
pub const BEFORE: (&str, &str) = ("One!$A$1", "One!$A$2:$A$3");
const AFTER: (&str, &str) = ("'It''s'!$A$1", "'It''s'!$A$2:$A$3");

pub fn drawn(chart: &str) -> Parts {
    let mut parts = book(&row(1, &number("A1", 1)), "<drawing r:id=\"rId1\"/>");
    let mut add = |name: &str, text: &str| put(&mut parts, name, text);
    add(
        "xl/worksheets/_rels/sheet1.xml.rels",
        &rels(&[("rId1", "drawing", "../drawings/drawing1.xml")]),
    );
    add(
        "xl/drawings/drawing1.xml",
        &format!("<wsDr xmlns:r=\"{R}\"><chart r:id=\"rId1\"/></wsDr>"),
    );
    add(
        "xl/drawings/_rels/drawing1.xml.rels",
        &rels(&[("rId1", "chart", "../charts/chart1.xml")]),
    );
    add(CHART, chart);
    add(CHART_RELS, &rels(&[("rId1", "chartColorStyle", "colors1.xml")]));
    add(COLORS, "<colors/>");
    let kinds = ["drawings/drawing1", "charts/chart1", "charts/colors1"];
    let kinds = kinds.map(|name| {
        let kind = name.rsplit('/').next().unwrap().trim_end_matches('1');
        format!("<Override PartName=\"/xl/{name}.xml\" ContentType=\"test/{kind}\"/>")
    });
    swap(
        &mut parts,
        "[Content_Types].xml",
        "</Types>",
        &format!("{}</Types>", kinds.concat()),
    );
    parts
}

fn rebuild(parts: &mut Parts, chart: &str) {
    put(parts, CHART, chart);
    parts.remove(CHART_RELS);
    parts.remove(COLORS);
    let link = "<Override PartName=\"/xl/charts/colors1.xml\" ContentType=\"test/colors\"/>";
    swap(parts, "[Content_Types].xml", link, "");
}

#[test]
fn a_chart_the_engine_rebuilds_keeps_its_looks_and_follows_its_cells() {
    let original = drawn(&chart(LOOKS, "<c:title/>", BEFORE));
    let edit = |parts: &mut Parts| rebuild(parts, &chart("", &title("Chart Title"), AFTER));
    weaves(&Engine::default(), &original, edit, |parts| {
        put(parts, CHART, &chart(LOOKS, "<c:title/>", AFTER));
    });
}

#[test]
fn a_chart_with_another_title_is_taken_as_the_engine_wrote_it() {
    let new = chart("", &title("New"), AFTER);
    let original = drawn(&chart(LOOKS, &title("Old"), BEFORE));
    let saved = Engine::default().save(&original, |parts| rebuild(parts, &new));
    let got = unzip(&saved.bytes);
    assert!(text_of(&got, CHART).contains("New"));
    assert!(text_of(&got, CHART).contains("It''s"));
    assert!(!got.contains_key(COLORS));
    assert_eq!(lost(&saved), vec![(Kind::Formatting, 1)]);
}

#[test]
fn a_chart_sheet_the_engine_drops_is_reported() {
    let places = [
        ("Numbers", "worksheet", "worksheets/sheet1.xml"),
        ("Plot", "chartsheet", "chartsheets/sheet1.xml"),
    ];
    let mut original = book(&row(1, &number("A1", 1)), "");
    let links = |all: &[(&str, &str, &str)]| {
        let ids = ["rId1", "rId2"];
        let all: Vec<_> = all
            .iter()
            .zip(ids)
            .map(|((_, kind, at), id)| (id, *kind, *at))
            .collect();
        rels(&all)
    };
    let names = |all: &[(&str, &str, &str)]| {
        let all: Vec<_> = all
            .iter()
            .zip(["1", "2"])
            .map(|((name, ..), id)| (*name, id))
            .collect();
        let row =
            |(name, id): &(&str, &str)| format!("<sheet name=\"{name}\" sheetId=\"{id}\" r:id=\"rId{id}\"/>");
        let rows: String = all.iter().map(row).collect();
        format!("<workbook xmlns=\"{S}\" xmlns:r=\"{R}\"><sheets>{rows}</sheets></workbook>")
    };
    let book_links = "xl/_rels/workbook.xml.rels";
    put(&mut original, "xl/workbook.xml", &names(&places));
    put(&mut original, book_links, &links(&places));
    put(&mut original, "xl/chartsheets/sheet1.xml", "<chartsheet/>");
    let saved = Engine::default().save(&original, |parts| {
        put(parts, "xl/workbook.xml", &names(&places[..1]));
        put(parts, book_links, &links(&places[..1]));
        parts.remove("xl/chartsheets/sheet1.xml");
        swap(parts, "xl/worksheets/sheet1.xml", "<v>1</v>", "<v>2</v>");
    });
    assert_eq!(saved.how, How::Woven);
    assert_eq!(lost(&saved), vec![(Kind::Charts, 1)]);
}

#[test]
fn a_chart_the_engine_read_its_own_way_is_edited_like_any_part() {
    let original = drawn(&chart(LOOKS, "", BEFORE));
    let edit = |parts: &mut Parts| swap(parts, CHART, "<c:barChart>", "<c:barChart><c:gapWidth/>");
    let engine = Engine::new(&["<a:gradFill/>"]);
    weaves(&engine, &original, edit, edit);
}

#[test]
fn a_lost_reference_is_not_taken_for_a_followed_one() {
    let original = drawn(&chart(LOOKS, "", BEFORE));
    let kept = |place: &str| format!("{place}</c:f></c:strRef></c:tx>{LOOKS}");
    let engine = Engine::default().turning(&kept("'It''s'!$A$1"), &kept("One!$A$9"));
    let saved = engine.save(&original, |parts| rebuild(parts, &chart("", "", AFTER)));
    assert_eq!(saved.how, How::EngineOnly);
}
