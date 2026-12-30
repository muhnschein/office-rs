// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use crate::sheets::*;
use keep::How;

const SHEET2: &str = "xl/worksheets/sheet2.xml";
const SHEET3: &str = "xl/worksheets/sheet3.xml";
const PHONETIC: &str = "<phoneticPr fontId=\"1\"/>";

fn numbers(from: u32) -> String {
    (1..5)
        .map(|at| row(at, &number(&format!("A{at}"), from + at)))
        .collect()
}

fn links(sheets: u32) -> String {
    let named = |at: u32| (format!("rIdS{at}"), format!("worksheets/sheet{at}.xml"));
    let own: Vec<(String, String)> = (1..=sheets).map(named).collect();
    let mut all: Vec<(&str, &str, &str)> = own
        .iter()
        .map(|(id, part)| (id.as_str(), "worksheet", part.as_str()))
        .collect();
    all.extend(&LINKS[1..]);
    rels(&all)
}

fn two_sheets(one: &str, two: &str) -> Parts {
    let mut parts = book(one, PHONETIC);
    put(&mut parts, BOOK_RELS, &links(2));
    put(&mut parts, BOOK, &tabs(&[("One", "1"), ("Two", "2")]));
    put(&mut parts, SHEET2, &sheet(two, ""));
    parts
}

fn tabs(all: &[(&str, &str)]) -> String {
    let ids: Vec<String> = (1..=all.len()).map(|at| format!("rIdS{at}")).collect();
    let own: Vec<(&str, &str, &str)> = all
        .iter()
        .zip(&ids)
        .map(|((name, number), id)| (*name, *number, id.as_str()))
        .collect();
    workbook(&own, "")
}

fn part_of(parts: &Parts, tab: &str) -> String {
    let after = |text: &str, from: &str| text.split_once(from).unwrap().1.to_string();
    let own = after(text_of(parts, BOOK), &format!("name=\"{tab}\""));
    let id = after(&own, "r:id=\"").split('"').next().unwrap().to_string();
    let link = after(text_of(parts, BOOK_RELS), &format!("Id=\"{id}\""));
    let target = after(&link, "Target=\"").split('"').next().unwrap().to_string();
    text_of(parts, &format!("xl/{target}")).to_string()
}

fn forgetful() -> Engine {
    Engine::new(&[PHONETIC])
}

fn saved(original: &Parts, edit: impl Fn(&mut Parts)) -> Parts {
    let saved = forgetful().save(original, edit);
    assert_eq!(saved.how, How::Woven);
    unzip(&saved.bytes)
}

#[test]
fn a_new_sheet_inherits_nothing_from_the_removed_one_whose_number_it_takes() {
    let got = saved(&two_sheets(&numbers(0), &numbers(50)), |parts| {
        put(parts, BOOK, &tabs(&[("Fresh", "1"), ("Two", "2")]));
        put(parts, SHEET1, &sheet(&row(1, &number("A1", 99)), ""));
    });
    assert_eq!(part_of(&got, "Fresh"), sheet(&row(1, &number("A1", 99)), ""));
    assert_eq!(part_of(&got, "Two"), sheet(&numbers(50), ""));
}

#[test]
fn a_new_sheet_inherits_nothing_from_the_removed_one_whose_place_it_takes() {
    let got = saved(&two_sheets(&numbers(0), &numbers(50)), |parts| {
        put(parts, BOOK, &tabs(&[("Fresh", "7"), ("Two", "2")]));
        put(parts, SHEET1, &sheet("", ""));
    });
    assert_eq!(part_of(&got, "Fresh"), sheet("", ""));
}

#[test]
fn a_renamed_sheet_keeps_what_the_engine_forgets() {
    let moved: String = (2..5)
        .map(|at| row(at + 1, &number(&format!("A{}", at + 1), at)))
        .collect();
    let data = format!("{}{moved}", row(1, &number("A1", 77)));
    let got = saved(&two_sheets(&numbers(0), &numbers(50)), |parts| {
        put(parts, BOOK, &tabs(&[("Renamed", "1"), ("Two", "2")]));
        put(parts, SHEET1, &sheet(&data, ""));
    });
    assert_eq!(part_of(&got, "Renamed"), sheet(&data, PHONETIC));
}

#[test]
fn a_renamed_empty_sheet_keeps_what_the_engine_forgets() {
    let got = saved(&two_sheets("", &numbers(50)), |parts| {
        put(parts, BOOK, &tabs(&[("Renamed", "1"), ("Two", "2")]));
    });
    assert_eq!(part_of(&got, "Renamed"), sheet("", PHONETIC));
}

#[test]
fn a_copy_that_takes_the_number_of_its_original_leaves_the_original_alone() {
    let got = saved(&two_sheets(&numbers(0), &numbers(50)), |parts| {
        put(parts, BOOK_RELS, &links(3));
        put(
            parts,
            BOOK,
            &tabs(&[("One (2)", "1"), ("One", "3"), ("Two", "2")]),
        );
        put(parts, SHEET2, &sheet(&numbers(0), ""));
        put(parts, SHEET3, &sheet(&numbers(50), ""));
    });
    assert_eq!(part_of(&got, "One"), sheet(&numbers(0), PHONETIC));
    assert_eq!(part_of(&got, "One (2)"), sheet(&numbers(0), ""));
}

#[test]
fn sheets_that_trade_names_keep_their_own_parts() {
    let got = saved(&two_sheets(&numbers(0), &numbers(50)), |parts| {
        put(parts, BOOK, &tabs(&[("Two", "1"), ("One", "2")]));
    });
    assert_eq!(part_of(&got, "Two"), sheet(&numbers(0), PHONETIC));
    assert_eq!(part_of(&got, "One"), sheet(&numbers(50), ""));
}
