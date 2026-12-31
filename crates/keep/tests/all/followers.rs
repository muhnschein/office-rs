// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::charts::{drawn, title, C, CHART};
use crate::common::*;
use crate::sheets::*;
use keep::{How, Kind};

fn chart(kind: &str, title: &str, series: &[(&str, &str)]) -> String {
    let all = series
        .iter()
        .map(|(name, values)| {
            format!(
                "<c:ser><c:tx><c:strRef><c:f>{name}</c:f></c:strRef></c:tx>\
                 <c:val><c:numRef><c:f>{values}</c:f></c:numRef></c:val></c:ser>"
            )
        })
        .collect::<Vec<_>>()
        .concat();
    format!(
        "<c:chartSpace xmlns:c=\"{C}\" xmlns:a=\"{A}\"><c:chart>{title}<c:plotArea><c:barChart>{kind}{all}\
         </c:barChart></c:plotArea></c:chart></c:chartSpace>"
    )
}

const ONE: &[(&str, &str)] = &[("One!$A$1", "One!$A$2:$A$3")];

#[test]
fn a_chart_the_person_changes_is_saved_or_named_as_lost() {
    let original = drawn(&chart("<c:barDir val=\"col\"/>", "", ONE));
    let saved = Engine::default().save(&original, |parts| {
        swap(parts, CHART, "<c:barDir val=\"col\"/>", "<c:barDir val=\"bar\"/>");
    });
    let got = unzip(&saved.bytes);
    let kept = text_of(&got, CHART).contains("<c:barDir val=\"bar\"/>");
    assert!(
        kept || !saved.lost.is_empty(),
        "{:?} {:?}",
        saved.how,
        lost(&saved)
    );
}

#[test]
fn a_title_the_person_gives_a_chart_is_saved_or_named_as_lost() {
    let original = drawn(&chart("", "", ONE));
    let saved = Engine::default().save(&original, |parts| {
        swap(parts, CHART, "<c:chart>", &format!("<c:chart>{}", title("Sales")));
    });
    let got = unzip(&saved.bytes);
    let kept = text_of(&got, CHART).contains("Sales");
    assert!(
        kept || !saved.lost.is_empty(),
        "{:?} {:?}",
        saved.how,
        lost(&saved)
    );
    assert_ne!(saved.how, How::Untouched);
}

const FILTER_NAME: &str = "<definedNames><definedName name=\"_xlnm._FilterDatabase\" localSheetId=\"0\" hidden=\"1\">One!$A$1:$A$3</definedName></definedNames>";

fn listed(from: u32) -> String {
    (0..3)
        .map(|at| row(from + at, &number(&format!("A{}", from + at), 10 + at)))
        .collect()
}

#[test]
fn a_filter_that_moves_down_takes_its_hidden_name_along() {
    let filter = |at: &str| format!("<autoFilter ref=\"{at}\"/>");
    let mut original = book(&listed(1), &filter("A1:A3"));
    put(
        &mut original,
        BOOK,
        &workbook(&[("One", "1", "rId1")], FILTER_NAME),
    );
    let engine = Engine::new(&[FILTER_NAME]);
    let saved = engine.save(&original, |parts| {
        put(parts, SHEET1, &sheet(&listed(3), &filter("A3:A5")));
    });
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(text_of(&got, SHEET1).contains(&filter("A3:A5")));
    let names = text_of(&got, BOOK);
    assert!(!names.contains("One!$A$1:$A$3"), "{names} {:?}", lost(&saved));
}

fn chained(sheets: &[(&str, &str, &str)], chain: &str) -> Parts {
    let second = sheet(&row(1, "<c r=\"A1\"><f>1+1</f><v>2</v></c>"), "");
    let mut links = LINKS.to_vec();
    links.push(("rId4", "worksheet", "worksheets/sheet2.xml"));
    links.push(("rId5", "calcChain", "calcChain.xml"));
    let mut parts = book_with(
        &row(1, "<c r=\"A1\"><f>2+2</f><v>4</v></c>"),
        "",
        &stylesheet("", FONT, &look(0, 0), ""),
        &links,
        &[("xl/worksheets/sheet2.xml", &second), ("xl/calcChain.xml", chain)],
    );
    put(&mut parts, BOOK, &workbook(sheets, ""));
    parts
}

#[test]
fn a_removed_sheet_leaves_no_cell_in_the_calculation_order() {
    let chain = format!("<calcChain xmlns=\"{S}\"><c r=\"A1\" i=\"1\"/><c r=\"A1\" i=\"2\"/></calcChain>");
    let original = chained(&[("One", "1", "rId1"), ("Two", "2", "rId4")], &chain);
    let link = format!("<Relationship Id=\"rId5\" Type=\"{R}/calcChain\" Target=\"calcChain.xml\"/>");
    let engine = Engine::new(&[&link]).dropping("xl/calcChain.xml");
    let saved = engine.save(&original, |parts| {
        put(parts, BOOK, &workbook(&[("One", "1", "rId1")], ""));
        let mut links = LINKS.to_vec();
        links.truncate(3);
        put(parts, BOOK_RELS, &rels(&links));
        parts.remove("xl/worksheets/sheet2.xml");
    });
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(!got.contains_key("xl/worksheets/sheet2.xml"));
    let left = got
        .get("xl/calcChain.xml")
        .map(|text| String::from_utf8_lossy(text).into_owned());
    assert!(
        left.as_deref().is_none_or(|chain| !chain.contains("i=\"2\"")),
        "{left:?} {:?}",
        lost(&saved)
    );
}

const TWO: &[(&str, &str)] = &[("One!$A$1", "One!$A$2:$A$3"), ("One!$B$1", "One!$B$2:$B$3")];

fn renamed(parts: &mut Parts, new: &str) {
    put(parts, BOOK, &workbook(&[("Two", "1", "rId1")], ""));
    put(parts, CHART, new);
}

#[test]
fn a_reference_only_the_original_chart_holds_follows_its_renamed_sheet() {
    let values = "<c:val><c:numRef><c:f>One!$A$2:$A$3</c:f></c:numRef></c:val>";
    let original = drawn(&chart("", "", ONE));
    let engine = Engine::new(&[values]);
    let told = chart("", "", ONE).replace(values, "");
    let saved = engine.save(&original, |parts| {
        renamed(parts, &told.replace("One!", "Two!"));
    });
    let got = unzip(&saved.bytes);
    let kept = text_of(&got, CHART);
    assert!(kept.contains("Two!$A$1"), "{kept}");
    assert!(
        !kept.contains("One!") || !saved.lost.is_empty(),
        "{:?} {:?} {kept}",
        saved.how,
        lost(&saved)
    );
}

#[test]
fn series_the_engine_writes_in_plot_order_keep_their_own_cells() {
    let ordered = |all: &[(&str, &str)], order: [u32; 2]| {
        let mut text = chart("", "", all);
        for at in order {
            text = text.replacen(
                "<c:ser><c:tx>",
                &format!("<c:ser><c:order val=\"{at}\"/><c:tx>"),
                1,
            );
        }
        text
    };
    let original = drawn(&ordered(TWO, [1, 0]));
    let turned: Vec<(&str, &str)> = TWO.iter().rev().copied().collect();
    let rebuilt = ordered(&turned, [0, 1]).replace("One!", "Two!");
    let saved = Engine::default().save(&original, |parts| renamed(parts, &rebuilt));
    let got = unzip(&saved.bytes);
    let kept = text_of(&got, CHART);
    let first = kept.split("</c:ser>").next().unwrap();
    assert!(
        (first.contains("<c:order val=\"1\"/>") && first.contains("Two!$A$1")) || !saved.lost.is_empty(),
        "{:?} {:?} {kept}",
        saved.how,
        lost(&saved)
    );
}

#[test]
fn a_reference_only_the_original_chart_holds_is_reported_once_its_cells_move() {
    let values = "<c:val><c:numRef><c:f>One!$A$2:$A$3</c:f></c:numRef></c:val>";
    let engine = Engine::new(&[values]);
    let mut original = drawn(&chart("", "", ONE));
    let old = listed(1);
    swap(&mut original, SHEET1, &row(1, &number("A1", 1)), &old);
    let typed = engine.save(&original, |parts| swap(parts, SHEET1, "<v>10</v>", "<v>11</v>"));
    let moved = engine.save(&original, |parts| swap(parts, SHEET1, &old, &listed(3)));
    assert_eq!((typed.how, moved.how), (How::Woven, How::Woven));
    assert_eq!(lost(&typed), []);
    assert_eq!(lost(&moved), [(Kind::Formatting, 1)]);
}

#[test]
fn a_chart_that_lost_only_its_looks_on_opening_follows_without_a_warning() {
    let looks = "<c:spPr><a:gradFill/></c:spPr><c:cache>kept</c:cache>";
    let engine = Engine::new(&[looks]);
    let mut original = drawn(&chart(looks, "", ONE));
    let old = listed(1);
    swap(&mut original, SHEET1, &row(1, &number("A1", 1)), &old);
    let saved = engine.save(&original, |parts| {
        swap(parts, SHEET1, &old, &listed(3));
        swap(parts, CHART, "One!$A$2:$A$3", "One!$A$4:$A$5");
    });
    let got = unzip(&saved.bytes);
    assert!(text_of(&got, CHART).contains("$A$4:$A$5"));
    assert!(text_of(&got, CHART).contains(looks));
    assert_eq!(lost(&saved), []);
}
