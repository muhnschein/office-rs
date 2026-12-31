// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use crate::slides::{engine, shape, slide, three, FORGOTTEN, LINKS, MAIN};

fn layouts() -> Parts {
    let mut o = three();
    let lay = |name: &str| format!("<p:sldLayout xmlns:p=\"{P}\"><p:cSld name=\"{name}\"/></p:sldLayout>");
    let master = format!("<p:sldMaster xmlns:p=\"{P}\" xmlns:r=\"{R}\"><p:sldLayoutIdLst><p:sldLayoutId id=\"1\" r:id=\"rId1\"/><p:sldLayoutId id=\"2\" r:id=\"rId2\"/></p:sldLayoutIdLst></p:sldMaster>");
    put(&mut o, "ppt/slideMasters/slideMaster1.xml", &master);
    put(
        &mut o,
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        &rels(&[
            ("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"),
            ("rId2", "slideLayout", "../slideLayouts/slideLayout2.xml"),
        ]),
    );
    put(&mut o, "ppt/slideLayouts/slideLayout1.xml", &lay("Title"));
    put(&mut o, "ppt/slideLayouts/slideLayout2.xml", &lay("Blank"));
    for i in 1..4 {
        put(
            &mut o,
            &format!("ppt/slides/_rels/slide{i}.xml.rels"),
            &rels(&[("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml")]),
        );
    }
    swap(&mut o, LINKS, "</Relationships>", &format!("<Relationship Id=\"rId1\" Type=\"{R}/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/></Relationships>"));
    swap(
        &mut o,
        MAIN,
        "<p:sldIdLst>",
        "<p:sldMasterIdLst><p:sldMasterId id=\"9\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>",
    );
    let types = "[Content_Types].xml";
    for n in [
        "slideMasters/slideMaster1",
        "slideLayouts/slideLayout1",
        "slideLayouts/slideLayout2",
    ] {
        swap(
            &mut o,
            types,
            "</Types>",
            &format!("<Override PartName=\"/ppt/{n}.xml\" ContentType=\"test/x\"/></Types>"),
        );
    }
    o
}

#[test]
fn another_layout_for_a_slide_arrives() {
    let link = "ppt/slides/_rels/slide2.xml.rels";
    for typed in [false, true] {
        let saved = engine().save(&layouts(), |parts| {
            swap(parts, link, "slideLayout1", "slideLayout2");
            if typed {
                swap(parts, "ppt/slides/slide2.xml", "second", "third");
            }
        });
        let got = unzip(&saved.bytes);
        assert!(
            text_of(&got, link).contains("slideLayout2.xml"),
            "typed {typed}: {:?} {:?} {}",
            saved.how,
            lost(&saved),
            text_of(&got, link)
        );
    }
}

#[test]
fn a_link_to_another_slide_arrives() {
    let link = "ppt/slides/_rels/slide1.xml.rels";
    let mut o = three();
    put(&mut o, link, &rels(&[("rId2", "slide", "slide2.xml")]));
    swap(
        &mut o,
        "ppt/slides/slide1.xml",
        "<a:t>",
        "<a:rPr><a:hlinkClick r:id=\"rId2\" action=\"ppaction://hlinksldjump\"/></a:rPr><a:t>",
    );
    let saved = engine().save(&o, |parts| swap(parts, link, "slide2.xml", "slide3.xml"));
    let got = unzip(&saved.bytes);
    assert!(
        text_of(&got, link).contains("slide3.xml"),
        "{:?} {:?} {}",
        saved.how,
        lost(&saved),
        text_of(&got, link)
    );
}

#[test]
fn a_new_slide_in_the_place_of_a_deleted_one_has_its_own_layout() {
    let saved = engine().save(&layouts(), |parts| {
        swap(
            parts,
            "ppt/slides/_rels/slide2.xml.rels",
            "slideLayout1",
            "slideLayout2",
        );
        put(
            parts,
            "ppt/slides/slide2.xml",
            &plain(&slide(&shape(40, "Other", "zzz"))),
        );
    });
    let got = unzip(&saved.bytes);
    let link = "ppt/slides/_rels/slide2.xml.rels";
    assert!(
        text_of(&got, link).contains("slideLayout2.xml"),
        "{:?} {:?} {}",
        saved.how,
        lost(&saved),
        text_of(&got, link)
    );
}

fn plain(text: &str) -> String {
    text.replace(FORGOTTEN, "")
}

#[test]
fn text_typed_into_an_empty_paragraph_stands_behind_its_settings() {
    let none = Engine::new(&[]);
    let new = "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:t>new</w:t></w:r></w:p>";
    for empty in ["<w:p/>", "<w:p></w:p>"] {
        body(
            &none,
            empty,
            (empty, new),
            (empty, &new.replace("<w:t>", "<w:t xml:space=\"preserve\">")),
        );
    }
    let path = "ppt/slides/slide1.xml";
    let new = "<a:p><a:pPr algn=\"ctr\"/><a:r><a:t>new</a:t></a:r></a:p>";
    let mut o = three();
    put(
        &mut o,
        path,
        &slide(&shape(2, "T", "x")).replace("<a:p><a:r><a:t>x</a:t></a:r></a:p>", "<a:p/>"),
    );
    weaves(
        &engine(),
        &o,
        |parts| swap(parts, path, "<a:p/>", new),
        |parts| swap(parts, path, "<a:p/>", new),
    );
}

#[test]
fn a_split_between_two_bookmark_ends_keeps_both() {
    let start = |id: u8, name: &str| format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{name}\"/>");
    let end = |id: u8| format!("<w:bookmarkEnd w:id=\"{id}\"/>");
    let run = |look: &str, text: &str| format!("<w:r>{look}<w:t>{text}</w:t></w:r>");
    let line = |first: u8, runs: &str, tail: &str| {
        format!(
            "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr>{}{runs}{}{tail}</w:p>",
            start(first, "one"),
            start(first + 1, "two")
        )
    };
    let original = line(0, &run("", "Text frame"), &format!("{}{}", end(1), end(0)));
    let old = line(1, &run("", "Text frame"), &format!("{}{}", end(2), end(1)));
    let engine = Engine::new(&[])
        .turning("w:id=\"1\"", "w:id=\"2\"")
        .turning("w:id=\"0\"", "w:id=\"1\"");
    let looks = format!("{}{}", run("", "Text fr"), run("<w:rPr><w:i/></w:rPr>", "ame"));
    let settings = "<w:pPr><w:jc w:val=\"center\"/></w:pPr>".to_owned();
    for runs in [run("", "Text frame"), run("", "Text frome"), looks] {
        let new = format!(
            "{}<w:p>{}</w:p>",
            line(1, &runs, &end(2)),
            settings.clone() + &end(1)
        );
        let saved = engine.save(&word(&original), |parts| {
            swap(parts, "word/document.xml", &old, &new);
        });
        let got = unzip(&saved.bytes);
        let got = text_of(&got, "word/document.xml");
        for id in [0, 1] {
            assert!(
                got.contains(&end(id)),
                "{runs} {id} {:?} {:?} {got}",
                saved.how,
                lost(&saved)
            );
        }
    }
}
