// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use crate::sheets::{book, row, sheet, text, SHEET1};
use keep::How;

const MAIN: &str = "word/document.xml";
const APP: &str = "docProps/app.xml";
const PREVIEW: &str = "docProps/thumbnail.png";
const ROOT: &str = "_rels/.rels";
const TITLES: &str = "<HeadingPairs><v:vector><v:lpstr>Title</v:lpstr></v:vector></HeadingPairs>\
    <TitlesOfParts><v:vector><v:lpstr>Private</v:lpstr></v:vector></TitlesOfParts>";
const LINKS: &str = "<HLinks><v:vector><v:lpwstr>https://private.example</v:lpwstr></v:vector></HLinks>";

fn app(more: &str) -> String {
    format!(
        "<Properties xmlns=\"e\" xmlns:v=\"v\"><Words>1</Words>{more}<Company>Ours</Company></Properties>"
    )
}

fn original(properties: &str) -> Parts {
    let mut parts = with_main(
        MAIN,
        &[
            (MAIN, &document("<w:p><w:r><w:t>Private</w:t></w:r></w:p>")),
            (APP, properties),
        ],
    );
    put(&mut parts, PREVIEW, "a picture of Private");
    let link = |id: &str, kind: &str, target: &str| {
        format!("<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/{kind}\" Target=\"{target}\"/>")
    };
    let more = [
        link("rId2", "package/2006/relationships/metadata/thumbnail", PREVIEW),
        link(
            "rId3",
            "officeDocument/2006/relationships/extended-properties",
            APP,
        ),
    ];
    let end = "</Relationships>";
    swap(&mut parts, ROOT, end, &format!("{}{end}", more.concat()));
    parts
}

fn publish(parts: &mut Parts) {
    swap(parts, MAIN, "Private", "Public");
}

fn assert_clean(bytes: &[u8], properties: &str) {
    let got = unzip(bytes);
    assert!(!got.contains_key(PREVIEW));
    assert!(!text_of(&got, ROOT).contains("thumbnail"));
    assert!(text_of(&got, MAIN).contains("Public"));
    assert_eq!(text_of(&got, APP), properties);
}

fn forgetful() -> Engine {
    Engine::new(&[TITLES, LINKS])
}

#[test]
fn an_edit_takes_the_old_preview_titles_and_links_along() {
    let original = original(&app(&[TITLES, LINKS].concat()));
    for engine in [forgetful(), forgetful().dropping(PREVIEW)] {
        let saved = engine.save(&original, publish);
        assert_eq!((saved.how, lost(&saved)), (How::Woven, vec![]));
        assert_clean(&saved.bytes, &app(""));
    }
}

fn numbered_anew(parts: &Parts) -> Parts {
    let mut out = parts.clone();
    let mut links = text_of(parts, ROOT).split(" Id=\"");
    let mut new = links.next().unwrap().to_owned();
    for (at, link) in links.enumerate() {
        let (_, rest) = link.split_once('"').unwrap();
        new.extend([" Id=\"r", &at.to_string(), "\"", rest]);
    }
    put(&mut out, ROOT, &new);
    out
}

#[test]
fn links_of_the_file_itself_may_get_other_numbers_without_the_preview() {
    let original = original(&app(""));
    let reopen = |bytes: &[u8]| Some(zip(&numbered_anew(&unzip(bytes))));
    let mut edited = numbered_anew(&original);
    publish(&mut edited);
    let saved = keep::save(&zip(&original), &zip(&edited), usize::MAX, &reopen);
    assert_eq!((saved.how, lost(&saved)), (How::Woven, vec![]));
    assert_clean(&saved.bytes, &app(""));
}

#[test]
fn an_old_preview_leaves_the_list_of_types_too() {
    let mut original = original(&app(""));
    let own = format!("<Override PartName=\"/{PREVIEW}\" ContentType=\"image/png\"/></Types>");
    swap(&mut original, "[Content_Types].xml", "</Types>", &own);
    let got = unzip(&forgetful().save(&original, publish).bytes);
    assert!(!text_of(&got, "[Content_Types].xml").contains(PREVIEW));
}

#[test]
fn old_titles_go_from_properties_the_engine_changed_as_well() {
    let saved = forgetful().save(&original(&app(TITLES)), |parts| {
        publish(parts);
        swap(parts, APP, "<Words>1<", "<Words>2<");
    });
    assert_eq!(saved.how, How::Woven);
    assert_clean(&saved.bytes, &app("").replace("<Words>1<", "<Words>2<"));
}

#[test]
fn an_unedited_file_keeps_its_preview_and_titles() {
    let original = original(&app(&[TITLES, LINKS].concat()));
    let saved = forgetful().dropping(PREVIEW).save(&original, |_| {});
    assert_eq!(saved.how, How::Untouched);
    assert_eq!(saved.bytes, zip(&original));
}

#[test]
fn the_engines_own_save_brings_no_old_preview_either() {
    let original = original(&app(TITLES));
    let mut edited = original.clone();
    publish(&mut edited);
    let saved = keep::save(&zip(&original), &zip(&edited), usize::MAX, &|_| None);
    assert_eq!(saved.how, How::EngineOnly);
    assert_clean(&saved.bytes, &app(""));
}

#[test]
fn properties_nobody_can_read_do_not_stop_a_save() {
    let mut original = original(&app(""));
    put(&mut original, APP, "<Properties");
    let saved = forgetful().save(&original, publish);
    assert_eq!(saved.how, How::Woven);
    assert_clean(&saved.bytes, "<Properties");
}

const STRINGS: &str = "xl/sharedStrings.xml";
const RICH: &str = "<r><t>Pri</t></r><rPh sb=\"0\" eb=\"1\"><t>sound</t></rPh><r><t>vate</t></r>";

fn listed(entries: &[&str], prefix: &str) -> String {
    let all = entries
        .iter()
        .map(|entry| format!("<{prefix}si>{entry}</{prefix}si>"))
        .collect::<Vec<_>>()
        .concat();
    let own = prefix.trim_end_matches(':');
    let colon = if own.is_empty() { "" } else { ":" };
    format!("<{prefix}sst xmlns{colon}{own}=\"{S}\">{all}</{prefix}sst>")
}

fn cells(texts: &[u32]) -> String {
    let all: String = texts
        .iter()
        .zip('A'..)
        .map(|(index, column)| text(&format!("{column}1"), *index))
        .collect();
    sheet(&row(1, &all), "")
}

fn assert_strings(ours: &str, edited: (&str, &[u32]), wanted: &str) {
    let mut original = book("", "");
    put(&mut original, SHEET1, &cells(&[0, 1, 2]));
    put(&mut original, STRINGS, ours);
    let engine = Engine::new(&[" forgotten"]).turning(RICH, "<t>Private</t>");
    let saved = engine.save(&original, |parts| {
        put(parts, STRINGS, edited.0);
        put(parts, SHEET1, &cells(edited.1));
    });
    assert_eq!((saved.how, lost(&saved)), (How::Woven, vec![]));
    assert_eq!(text_of(&unzip(&saved.bytes), STRINGS), wanted);
}

#[test]
fn a_text_no_cell_shows_any_more_leaves_the_list_of_texts() {
    for secret in ["<t>Private</t>", "<t>Private\r\n</t>", RICH] {
        assert_strings(
            &listed(&[secret, "<t>b</t>", "<t>c</t>"], ""),
            (
                &listed(&["<t>Public</t>", "<t>b</t>", "<t>c</t>"], ""),
                &[0, 1, 2],
            ),
            &listed(&["<t/>", "<t>b</t>", "<t>c</t>", "<t>Public</t>"], ""),
        );
    }
}

#[test]
fn a_text_goes_without_a_new_one_and_under_the_names_of_the_file() {
    let all = |first: &str| listed(&[first, "<x:t>b</x:t>", "<x:t>c</x:t>"], "x:");
    assert_strings(
        &all("<x:t>Private</x:t>"),
        (&listed(&["<x:t>b</x:t>", "<x:t>c</x:t>"], "x:"), &[1, 0, 1]),
        &all("<x:t/>"),
    );
}

#[test]
fn a_text_another_cell_shows_stays_and_so_does_one_the_engine_never_knew() {
    let before = listed(&["<t>a</t>", "<t>b</t>", "<t>c</t>", "<t>d forgotten</t>"], "");
    let after = listed(&["<t>b</t>", "<t>a</t>", "<t>c</t>"], "");
    assert_strings(&before, (&after, &[0, 0, 2]), &before);
}

#[test]
fn an_empty_entry_of_the_list_is_left_as_it_is() {
    let ours = format!("<sst xmlns=\"{S}\"><si><t>a</t></si><si/><si><t>c</t></si></sst>");
    let edited = listed(&["<t>c</t>"], "");
    assert_strings(&ours, (&edited, &[0, 0, 0]), &ours.replace("<t>a</t>", "<t/>"));
}
