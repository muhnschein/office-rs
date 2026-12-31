// SPDX-License-Identifier: LGPL-2.1-or-later
use std::io::{Cursor, Write};

use crate::common::*;
use ::zip::write::SimpleFileOptions;
use ::zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter};
use keep::{How, Kind};

const MAIN: &str = "word/document.xml";
const STRICT: &str = "http://purl.oclc.org/ooxml/";

fn para(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

#[test]
fn a_file_no_package_can_be_read_from_is_the_engines_alone() {
    let edited = zip(&word(&para("a")));
    let saved = keep::save(b"encrypted", edited.clone(), usize::MAX, &|_| None);
    assert_eq!(saved.how, How::EngineOnly);
    assert_eq!(saved.bytes, edited);
    assert_eq!(lost(&saved), vec![(Kind::Unknown, 1)]);
}

#[test]
fn nothing_changed_gives_the_original_bytes() {
    let original = word(&para("a"));
    let saved = Engine::new(&["<w:sectPr/>"]).save(&original, |_| {});
    assert_eq!(saved.how, How::Untouched);
    assert_eq!(saved.bytes, zip(&original));
    assert_eq!(lost(&saved), vec![]);
}

#[test]
fn an_engine_that_reads_the_result_differently_gets_its_own_save() {
    let theme = [(
        "word/_rels/document.xml.rels",
        rels(&[("rId1", "theme", "theme1.xml")]),
    )];
    let more = [
        (MAIN, document(&para("a"))),
        ("word/theme1.xml", "<t/>".to_owned()),
    ];
    let all: Vec<(&str, &str)> = theme.iter().chain(&more).map(|(n, t)| (*n, t.as_str())).collect();
    let original = with_main(MAIN, &all);
    let mut edited = word(&para("a"));
    swap(&mut edited, MAIN, ">a<", ">b<");
    let (first, edited) = (zip(&original), zip(&edited));
    let other = zip(&word(&para("something else")));
    let known = [first.clone(), edited.clone()];
    let reopen = |bytes: &[u8]| known.iter().find(|k| *k == bytes).or(Some(&other)).cloned();
    let saved = keep::save(&first, edited.clone(), usize::MAX, &reopen);
    assert_eq!(saved.how, How::EngineOnly);
    assert_eq!(saved.bytes, edited);
    assert_eq!(lost(&saved), vec![(Kind::Formatting, 1)]);
}

#[test]
fn an_engine_that_cannot_read_the_result_gets_its_own_save() {
    let original = word(&para("a"));
    let mut edited = original.clone();
    swap(&mut edited, MAIN, ">a<", ">b<");
    let first = zip(&original);
    let reopen = |bytes: &[u8]| (bytes == first).then(|| first.clone());
    let saved = keep::save(&first, zip(&edited), usize::MAX, &reopen);
    assert_eq!(saved.how, How::EngineOnly);
}

#[test]
fn a_result_only_equal_to_the_reopened_edit_is_accepted() {
    let original = word(&para("a"));
    let engine = Engine::default().turning(">b<", ">c<");
    let saved = engine.save(&original, |parts| swap(parts, MAIN, ">a<", ">b<"));
    assert_eq!(saved.how, How::Woven);
    assert!(text_of(&unzip(&saved.bytes), MAIN).contains(">b<"));
}

#[test]
fn a_refused_weave_falls_back_step_by_step() {
    let original = word(&format!(
        "<w:p w:rsidR=\"1\"><w:r><w:t>a</w:t></w:r></w:p>{}",
        para("one two")
    ));
    let mut edited = word(&format!("{}{}", para("a"), para("one two")));
    let (first, plain) = (zip(&original), zip(&edited));
    swap(&mut edited, MAIN, ">one two<", ">one 2<");
    let wanted = zip(&edited);
    for (refused, how) in [(1, How::Coarse), (2, How::PartsReplaced)] {
        let calls = std::cell::Cell::new(0);
        let reopen = |bytes: &[u8]| {
            if bytes == first || bytes == wanted {
                return Some(if bytes == first {
                    plain.clone()
                } else {
                    wanted.clone()
                });
            }
            calls.set(calls.get() + 1);
            Some(if calls.get() <= refused {
                plain.clone()
            } else {
                wanted.clone()
            })
        };
        let saved = keep::save(&first, wanted.clone(), usize::MAX, &reopen);
        assert_eq!(saved.how, how);
        let formatting = lost(&saved).contains(&(Kind::Formatting, 1));
        assert_eq!(formatting, how == How::PartsReplaced);
    }
}

#[test]
fn the_engines_own_save_names_what_it_drops() {
    let links = rels(&[
        ("rId1", "vbaProject", "vbaProject.bin"),
        ("rId2", "image", "media/image1.png"),
        ("rId3", "image", "media/image2.png"),
        ("rId4", "chart", "chart1.xml"),
    ]);
    let body = format!(
        "{}<w:p><w:ins w:author=\"A\"><w:r><w:t>new</w:t></w:r></w:ins><w:r><w:fldChar w:fldCharType=\"begin\"/></w:r>\
         <w:bookmarkStart w:id=\"1\" w:name=\"_GoBack\"/><w:bookmarkStart w:id=\"2\" w:name=\"b\"/><w:sdt/></w:p>\
         <mc:AlternateContent xmlns:mc=\"m\"><mc:Choice><w:pict/></mc:Choice><mc:Fallback><w:pict/></mc:Fallback></mc:AlternateContent>",
        para("a b")
    );
    let original = with_main(
        MAIN,
        &[
            (MAIN, &document(&body)),
            ("word/_rels/document.xml.rels", &links),
            ("word/vbaProject.bin", "m"),
            ("word/media/image1.png", "same"),
            ("word/media/image2.png", "same"),
            ("word/chart1.xml", "<c/>"),
        ],
    );
    let left = zip(&word(&para("a c")));
    let kept = zip(&word(&para("a b")));
    let first = zip(&original);
    let reopen = |bytes: &[u8]| (bytes == first).then(|| kept.clone());
    let saved = keep::save(&first, left, usize::MAX, &reopen);
    assert_eq!(saved.how, How::EngineOnly);
    let wanted = vec![
        (Kind::Text, 3),
        (Kind::Pictures, 1),
        (Kind::Drawings, 1),
        (Kind::Charts, 1),
        (Kind::Macros, 1),
        (Kind::TrackedChanges, 1),
        (Kind::Fields, 1),
        (Kind::ContentControls, 1),
        (Kind::Bookmarks, 1),
        (Kind::Formatting, 1),
    ];
    assert_eq!(lost(&saved), wanted);
}

#[test]
fn what_the_person_deleted_is_not_called_lost() {
    let original = word(&format!("{}{}", para("a"), para("longer text")));
    let saved = Engine::default().save(&original, |parts| swap(parts, MAIN, &para("longer text"), ""));
    assert_eq!(saved.how, How::Woven);
    assert_eq!(lost(&saved), vec![]);
}

fn strict() -> Parts {
    let mut parts = word(&para("a"));
    for name in [MAIN, "_rels/.rels"] {
        let text = text_of(&parts, name)
            .replace(&format!("\"{W}\""), &format!("\"{STRICT}wordprocessingml/main\""))
            .replace(
                &format!("\"{R}\""),
                &format!("\"{STRICT}officeDocument/relationships\""),
            )
            .replace(
                &format!("{R}/"),
                &format!("{STRICT}officeDocument/relationships/"),
            );
        put(&mut parts, name, &text);
    }
    swap(
        &mut parts,
        MAIN,
        "<w:document ",
        "<w:document w:conformance=\"strict\" conformance=\"strict\" ",
    );
    parts
}

#[test]
fn a_strict_file_becomes_a_usual_one() {
    let mut original = strict();
    let more = format!(
        "<Relationship Id=\"r2\" Type=\"{STRICT}officeDocument/relationships/extendedProperties\" Target=\"a.xml\"/>\
         <Relationship Id=\"r3\" Type=\"{STRICT}officeDocument/relationships/customProperties\" Target=\"b.xml\"/>\
         <Relationship Id=\"r4\" Type=\"{STRICT}officeDocument/relationships/metadata/thumbnail\" Target=\"c.png\"/></Relationships>"
    );
    swap(&mut original, "_rels/.rels", "</Relationships>", &more);
    let got = unzip(&keep::transitional(&zip(&original)).unwrap());
    let main = document(&para("a")).replace("<w:document ", "<w:document w:conformance=\"strict\" ");
    assert_eq!(text_of(&got, MAIN), main);
    let links = text_of(&got, "_rels/.rels");
    for kind in [
        format!("{R}/officeDocument"),
        format!("{R}/extended-properties"),
        format!("{R}/custom-properties"),
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail".to_owned(),
    ] {
        assert!(links.contains(&format!("Type=\"{kind}\"")), "{links}");
    }
}

#[test]
fn only_a_strict_file_needs_converting() {
    assert!(keep::transitional(&zip(&word(&para("a")))).is_none());
    assert!(keep::transitional(b"no package").is_none());
}

#[test]
fn a_strict_original_is_never_woven() {
    let saved = Engine::default().save(&strict(), |parts| swap(parts, MAIN, ">a<", ">b<"));
    assert_eq!(saved.how, How::EngineOnly);
}

#[test]
fn part_names_that_differ_only_in_case_are_refused() {
    let mut original = word(&para("a"));
    put(&mut original, "Word/Document.xml", "<other/>");
    let saved = Engine::default().save(&original, |parts| swap(parts, MAIN, ">a<", ">b<"));
    assert_eq!(saved.how, How::EngineOnly);
    assert_eq!(lost(&saved), vec![(Kind::Unknown, 1)]);
}

fn chained(length: usize, last: &str) -> Parts {
    let mut parts = word(&para("a"));
    put(
        &mut parts,
        "word/_rels/document.xml.rels",
        &rels(&[("rId1", "x", "p0.xml")]),
    );
    for i in 0..length {
        let next = format!("p{}.xml", i + 1);
        put(&mut parts, &format!("word/p{i}.xml"), "<a/>");
        put(
            &mut parts,
            &format!("word/_rels/p{i}.xml.rels"),
            &rels(&[("rId1", "x", &next)]),
        );
    }
    put(&mut parts, &format!("word/p{length}.xml"), last);
    parts
}

#[test]
fn an_edit_at_the_end_of_a_long_chain_of_parts_arrives() {
    let new = chained(300, "<a>1</a>");
    let edit = |parts: &mut Parts| *parts = new.clone();
    weaves(&Engine::default(), &chained(300, "<a/>"), edit, edit);
}

#[test]
fn a_new_long_chain_of_parts_comes_along() {
    let saved = Engine::default().save(&word(&para("a")), |parts| *parts = chained(300, "<a/>"));
    assert_eq!(saved.how, How::Woven);
    let names = |parts: &Parts| parts.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(&unzip(&saved.bytes)), names(&chained(300, "<a/>")));
}

#[test]
fn too_little_room_gives_the_engines_own_save_and_says_so() {
    let original = zip(&word(&para("one").repeat(100)));
    let mut edited = word(&para("one").repeat(100));
    swap(&mut edited, MAIN, "one", "two");
    let reopen = |bytes: &[u8]| Some(bytes.to_vec());
    let how = |room: usize| {
        let saved = keep::save(&original, zip(&edited), room, &reopen);
        (
            saved.how,
            saved.lost.iter().any(|loss| loss.kind == Kind::Unknown),
        )
    };
    assert_eq!(how(1 << 20), (How::Woven, false));
    assert_eq!(how(1 << 16), (How::EngineOnly, true));
    assert_eq!(how(1 << 12), (How::EngineOnly, true));
}

#[test]
fn an_original_part_that_cannot_be_read_is_unknown() {
    let links = |parts: &mut Parts| {
        put(
            parts,
            "word/_rels/document.xml.rels",
            &rels(&[("rId1", "x", "odd.xml")]),
        );
    };
    let mut original = word(&para("a"));
    links(&mut original);
    let mut kept = original.clone();
    put(&mut original, "word/odd.xml", "<a><b></a>");
    put(&mut kept, "word/odd.xml", "<a/>");
    let mut edited = kept.clone();
    swap(&mut edited, MAIN, ">a<", ">b<");
    let first = zip(&original);
    let reopen = |bytes: &[u8]| (bytes == first).then(|| zip(&kept));
    let saved = keep::save(&first, zip(&edited), usize::MAX, &reopen);
    assert_eq!(lost(&saved), vec![(Kind::Unknown, 1), (Kind::Formatting, 1)]);
}

#[test]
fn a_part_that_says_it_is_shorter_than_it_is_is_refused() {
    let mut original = zip(&word(&para("a")));
    let (name, size) = (MAIN.as_bytes(), document(&para("a")).len());
    let size = u32::try_from(size).unwrap();
    let at = original.windows(name.len()).rposition(|w| w == name).unwrap() - 46;
    assert_eq!(original[at + 24..at + 28], size.to_le_bytes());
    original[at + 24..at + 28].copy_from_slice(&(size - 9).to_le_bytes());
    let reopen = |bytes: &[u8]| Some(bytes.to_vec());
    let saved = keep::save(&original, zip(&word(&para("b"))), usize::MAX, &reopen);
    assert_eq!(saved.how, How::EngineOnly);
}

#[test]
fn untouched_parts_are_copied_byte_for_byte() {
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let day = DateTime::from_date_and_time(2001, 2, 3, 4, 5, 6).unwrap();
    let parts = with_main(
        MAIN,
        &[
            (MAIN, &document(&para("a"))),
            ("word/theme.xml", &"<t/>".repeat(99)),
        ],
    );
    for (name, bytes) in &parts {
        out.start_file(name.as_str(), stored.last_modified_time(day))
            .unwrap();
        out.write_all(bytes).unwrap();
    }
    let original = out.finish().unwrap().into_inner();
    let mut edited = parts.clone();
    swap(&mut edited, MAIN, ">a<", ">b<");
    let reopen = |bytes: &[u8]| Some(zip(&unzip(bytes)));
    let saved = keep::save(&original, zip(&edited), usize::MAX, &reopen);
    let mut got = ZipArchive::new(Cursor::new(&saved.bytes)).unwrap();
    let theme = got.by_name("word/theme.xml").unwrap();
    assert_eq!(theme.compression(), CompressionMethod::Stored);
    assert_eq!(theme.last_modified(), Some(day));
}
