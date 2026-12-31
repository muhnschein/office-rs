// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use keep::How;

pub const MAIN: &str = "ppt/presentation.xml";
pub const LINKS: &str = "ppt/_rels/presentation.xml.rels";
pub const FORGOTTEN: &str = "<p:extLst><p:ext uri=\"x\"/></p:extLst>";

pub fn shape(id: u32, name: &str, text: &str) -> String {
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/>\
         <p:txBody><a:bodyPr/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>"
    )
}

pub fn slide(shapes: &str) -> String {
    format!("<p:sld xmlns:p=\"{P}\" xmlns:a=\"{A}\" xmlns:r=\"{R}\"><p:cSld><p:spTree>{shapes}</p:spTree></p:cSld>{FORGOTTEN}</p:sld>")
}

pub fn deck(list: &[(&str, &str)]) -> String {
    let all = list
        .iter()
        .map(|(id, rel)| format!("<p:sldId id=\"{id}\" r:id=\"{rel}\"/>"))
        .collect::<Vec<_>>()
        .concat();
    format!("<p:presentation xmlns:p=\"{P}\" xmlns:r=\"{R}\"><p:sldIdLst>{all}</p:sldIdLst><p:sldSz cx=\"1\" cy=\"2\"/></p:presentation>")
}

fn slides(texts: &[&str]) -> Vec<String> {
    texts
        .iter()
        .enumerate()
        .map(|(i, text)| slide(&shape(2, &format!("Box {i}"), text)))
        .collect()
}

const TEXTS: &[&str] = &[
    "the first slide says hello",
    "numbers for the second quarter",
    "thank you all",
];

pub fn three() -> Parts {
    let all = slides(TEXTS);
    let links = rels(&[
        ("rId5", "slide", "slides/slide1.xml"),
        ("rId6", "slide", "slides/slide2.xml"),
        ("rId7", "slide", "slides/slide3.xml"),
    ]);
    with_main(
        MAIN,
        &[
            (MAIN, &deck(&[("300", "rId5"), ("310", "rId6"), ("320", "rId7")])),
            (LINKS, &links),
            ("ppt/slides/slide1.xml", &all[0]),
            ("ppt/slides/slide2.xml", &all[1]),
            ("ppt/slides/slide3.xml", &all[2]),
        ],
    )
}

pub fn engine() -> Engine {
    Engine::new(&[FORGOTTEN])
        .turning("id=\"300\"", "id=\"256\"")
        .turning("id=\"310\"", "id=\"257\"")
        .turning("id=\"320\"", "id=\"258\"")
}

fn plain(text: &str) -> String {
    text.replace(FORGOTTEN, "")
}

fn reorder(parts: &mut Parts, order: &[&str]) {
    for (at, text) in order.iter().enumerate() {
        put(parts, &format!("ppt/slides/slide{}.xml", at + 1), &plain(text));
    }
}

#[test]
fn typing_on_a_slide_touches_that_slide_only() {
    let second = "ppt/slides/slide2.xml";
    let edit = |parts: &mut Parts| swap(parts, second, "second", "third");
    weaves(&engine(), &three(), edit, edit);
}

#[test]
fn a_moved_slide_keeps_its_part_and_number() {
    let all = slides(TEXTS);
    let edit = |parts: &mut Parts| reorder(parts, &[&all[1], &all[0], &all[2]]);
    let saved = engine().save(&three(), edit);
    let mut wanted = three();
    let list = [("310", "rId6"), ("300", "rId5"), ("320", "rId7")];
    put(&mut wanted, MAIN, &deck(&list));
    let got = unzip(&saved.bytes);
    assert_eq!(text_of(&got, MAIN), text_of(&wanted, MAIN));
    assert_eq!(
        got.get("ppt/slides/slide1.xml"),
        wanted.get("ppt/slides/slide1.xml")
    );
    assert_eq!(
        got.get("ppt/slides/slide2.xml"),
        wanted.get("ppt/slides/slide2.xml")
    );
}

#[test]
fn a_deleted_slide_leaves_the_others_theirs() {
    let all = slides(TEXTS);
    let edit = |parts: &mut Parts| {
        reorder(parts, &[&all[0], &all[2]]);
        parts.remove("ppt/slides/slide3.xml");
        put(parts, MAIN, &deck(&[("256", "rId5"), ("257", "rId6")]));
        let links = [
            ("rId5", "slide", "slides/slide1.xml"),
            ("rId6", "slide", "slides/slide2.xml"),
        ];
        put(parts, LINKS, &rels(&links));
    };
    let saved = engine().save(&three(), edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(!got.contains_key("ppt/slides/slide2.xml"));
    assert_eq!(text_of(&got, "ppt/slides/slide3.xml"), all[2]);
    assert_eq!(text_of(&got, MAIN), deck(&[("300", "rId5"), ("320", "rId7")]));
}

#[test]
fn a_new_slide_gets_a_free_number_and_part() {
    let all = slides(TEXTS);
    let new = plain(&slide(&shape(2, "Box 9", "something else entirely")));
    let edit = |parts: &mut Parts| {
        put(parts, "ppt/slides/slide4.xml", &plain(&all[2]));
        put(parts, "ppt/slides/slide3.xml", &new);
        put(
            parts,
            MAIN,
            &deck(&[("256", "rId5"), ("257", "rId6"), ("258", "rId7"), ("259", "rId8")]),
        );
        let links = [
            ("rId5", "slide", "slides/slide1.xml"),
            ("rId6", "slide", "slides/slide2.xml"),
            ("rId7", "slide", "slides/slide3.xml"),
            ("rId8", "slide", "slides/slide4.xml"),
        ];
        put(parts, LINKS, &rels(&links));
    };
    let saved = engine().save(&three(), edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, "ppt/slides/slide3.xml"), all[2]);
    assert_eq!(text_of(&got, "ppt/slides/slide4.xml"), new);
    let main = text_of(&got, MAIN);
    let ids = numbers(main);
    assert_eq!((ids[0], ids[1], ids[3]), ("300", "310", "320"));
    assert!(!TAKEN.contains(&ids[2]), "{main}");
}

fn numbers(main: &str) -> Vec<&str> {
    let rows = main.split("sldId id=\"").skip(1);
    rows.map(|row| row.split('"').next().unwrap()).collect()
}

fn listing(parts: &mut Parts, all: &[&str]) {
    let names: Vec<[String; 3]> = (0..all.len())
        .map(|i| {
            let part = format!("slides/slide{}.xml", i + 1);
            [(256 + i).to_string(), format!("rId{}", i + 5), part]
        })
        .collect();
    let list: Vec<_> = names.iter().map(|[id, rel, _]| (&**id, &**rel)).collect();
    let links: Vec<_> = names
        .iter()
        .map(|[_, rel, part]| (&**rel, "slide", &**part))
        .collect();
    put(parts, MAIN, &deck(&list));
    put(parts, LINKS, &rels(&links));
    reorder(parts, all);
}

#[test]
fn a_slide_added_after_a_move_shares_its_number_with_no_other() {
    let all = slides(TEXTS);
    let new = slide(&shape(2, "Box 9", "something else entirely"));
    for (order, wanted) in [
        ([&new, &all[1], &all[0], &all[2]], ["", "310", "300", "320"]),
        ([&all[1], &new, &all[0], &all[2]], ["310", "", "300", "320"]),
        ([&all[2], &all[0], &all[1], &new], ["320", "300", "310", ""]),
    ] {
        let edit = |parts: &mut Parts| listing(parts, &order.map(|text| &**text));
        let saved = engine().save(&three(), edit);
        let got = unzip(&saved.bytes);
        let ids = numbers(text_of(&got, MAIN));
        let known: Vec<&str> = ids
            .iter()
            .map(|id| if TAKEN.contains(id) { *id } else { "" })
            .collect();
        assert_eq!((saved.how, known), (How::Woven, wanted.to_vec()), "{ids:?}");
    }
}

fn boxed((id, text): &(u32, &str)) -> String {
    slide(&shape(*id, "Box", text))
}

#[test]
fn a_slide_is_known_by_its_shapes_before_its_words() {
    let (first, second) = ("report for the first quarter", "report for the second quarter");
    let known = [(2, first), (3, second), (4, "")];
    let original = boxes(&known);
    for after in [
        [
            (2, "a report for the first quarter"),
            (9, first),
            known[1],
            known[2],
        ],
        [known[0], (9, "report for the first quarters"), known[1], known[2]],
        [(2, "nothing"), (9, first), (3, first), known[2]],
        [known[0], (9, ""), (4, "bye"), known[1]],
        [(4, "bye"), (3, first), (2, second), (9, "")],
    ] {
        let new = after.each_ref().map(boxed);
        let saved = engine().save(&original, |parts| {
            listing(parts, &new.each_ref().map(|text| &**text));
        });
        let got = unzip(&saved.bytes);
        let ids = numbers(text_of(&got, MAIN));
        for (at, (own, _)) in known.iter().enumerate() {
            let place = after.iter().position(|(id, _)| id == own).unwrap();
            assert_eq!(ids[place], TAKEN[at], "{after:?}");
            let part = format!("ppt/slides/slide{}.xml", at + 1);
            let part = text_of(&got, &part);
            assert!(
                part.contains(FORGOTTEN) && part.contains(after[place].1),
                "{part}"
            );
        }
        assert_eq!(saved.how, How::Woven);
    }
}

fn boxes(known: &[(u32, &str); 3]) -> Parts {
    let mut original = three();
    for (at, own) in known.iter().enumerate() {
        let path = format!("ppt/slides/slide{}.xml", at + 1);
        put(&mut original, &path, &boxed(own));
    }
    original
}

#[test]
fn a_slide_with_other_shapes_in_its_place_stays_the_same_slide() {
    let first = "ppt/slides/slide1.xml";
    let known = [(2, "old"), (3, "second"), (4, "third")];
    for (before, after) in [
        (boxed(&known[0]), boxed(&(9, "new"))),
        (boxed(&known[0]), slide("")),
        (slide(""), boxed(&(9, "new"))),
    ] {
        let mut original = boxes(&known);
        put(&mut original, first, &before);
        let saved = engine().save(&original, |parts| put(parts, first, &plain(&after)));
        let got = unzip(&saved.bytes);
        assert_eq!((saved.how, lost(&saved)), (How::Woven, vec![]));
        assert_eq!(numbers(text_of(&got, MAIN)), TAKEN);
        assert_eq!(text_of(&got, first), after);
    }
}

#[test]
fn a_new_slide_takes_nothing_from_one_deleted_elsewhere() {
    let known = [(2, "old"), (3, "second"), (4, "third")];
    let new = boxed(&(9, "new"));
    let after = [boxed(&known[1]), boxed(&known[2]), new.clone()];
    let edit = |parts: &mut Parts| listing(parts, &after.each_ref().map(|text| &**text));
    let saved = engine().save(&boxes(&known), edit);
    let got = unzip(&saved.bytes);
    let ids = numbers(text_of(&got, MAIN));
    assert_eq!((saved.how, &ids[..2]), (How::Woven, &["310", "320"][..]));
    assert!(!TAKEN.contains(&ids[2]), "{ids:?}");
    assert!(!got.contains_key("ppt/slides/slide1.xml"));
    assert_eq!(text_of(&got, "ppt/slides/slide4.xml"), plain(&new));
}

const TAKEN: &[&str] = &["300", "310", "320"];

#[test]
fn renumbered_shapes_keep_their_own_numbers_and_the_new_one_gets_a_free_one() {
    let (a, b) = (shape(12, "Title 11", "head"), shape(4, "Body 3", "text"));
    let path = "ppt/slides/slide1.xml";
    let mut original = three();
    put(&mut original, path, &slide(&format!("{a}{b}")));
    let engine = engine()
        .turning("id=\"12\"", "id=\"2\"")
        .turning("id=\"4\" name=\"Body", "id=\"3\" name=\"Body");
    let new = shape(4, "Text 3", "new");
    let edit = |parts: &mut Parts| swap(parts, path, "</p:spTree>", &format!("{new}</p:spTree>"));
    let wish = shape(13, "Text 3", "new");
    weaves(&engine, &original, edit, |parts| {
        swap(parts, path, "</p:spTree>", &format!("{wish}</p:spTree>"));
    });
}

const MASTER: &str = "ppt/slideMasters/slideMaster1.xml";

fn master(layouts: &[(&str, &str)], odd: &str) -> String {
    let all = layouts
        .iter()
        .map(|(id, rel)| format!("<p:sldLayoutId id=\"{id}\" r:id=\"{rel}\"/>"))
        .collect::<Vec<_>>()
        .concat();
    format!("<p:sldMaster xmlns:p=\"{P}\" xmlns:r=\"{R}\"><p:cSld{odd}/><p:sldLayoutIdLst>{all}</p:sldLayoutIdLst></p:sldMaster>")
}

fn layout(name: &str) -> String {
    format!("<p:sldLayout xmlns:p=\"{P}\" xmlns:a=\"{A}\"><p:cSld name=\"{name}\"/></p:sldLayout>")
}

fn with_master(ids: (&str, &str), layouts: &[(&str, &str)], links: &[(&str, &str, &str)]) -> Parts {
    let main = format!(
        "<p:presentation xmlns:p=\"{P}\" xmlns:r=\"{R}\"><p:sldMasterIdLst><p:sldMasterId id=\"{}\" r:id=\"{}\"/></p:sldMasterIdLst></p:presentation>",
        ids.0, ids.1
    );
    with_main(
        MAIN,
        &[
            (MAIN, &main),
            (
                LINKS,
                &rels(&[("rId1", "slideMaster", "slideMasters/slideMaster1.xml")]),
            ),
            (MASTER, &master(layouts, " odd=\"1\"")),
            ("ppt/slideMasters/_rels/slideMaster1.xml.rels", &rels(links)),
            ("ppt/slideLayouts/slideLayout1.xml", &layout("One")),
        ],
    )
}

#[test]
fn a_new_layout_gets_a_number_no_master_or_layout_has() {
    let one = ("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml");
    let original = with_master(("2147483700", "rId1"), &[("2147483699", "rId1")], &[one]);
    let engine = Engine::new(&[" odd=\"1\""])
        .turning("2147483700", "2147483648")
        .turning("2147483699", "2147483649")
        .turning("2147483701", "2147483650");
    let edit = |parts: &mut Parts| {
        put(
            parts,
            MASTER,
            &master(&[("2147483649", "rId1"), ("2147483700", "rId2")], ""),
        );
        let two = ("rId2", "slideLayout", "../slideLayouts/slideLayout2.xml");
        put(
            parts,
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            &rels(&[one, two]),
        );
        put(parts, "ppt/slideLayouts/slideLayout2.xml", &layout("Two"));
    };
    let saved = engine.save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    let wanted = master(&[("2147483699", "rId1"), ("2147483701", "rId2")], " odd=\"1\"");
    assert_eq!(text_of(&got, MASTER), wanted);
    assert_eq!(text_of(&got, "ppt/slideLayouts/slideLayout2.xml"), layout("Two"));
}

fn diagram(rel: &str) -> String {
    format!("<dgm:dataModel xmlns:dgm=\"d\"><dgm:extLst><dsp:dataModelExt xmlns:dsp=\"e\" relId=\"{rel}\"/></dgm:extLst></dgm:dataModel>")
}

#[test]
fn a_new_diagram_points_to_its_own_drawing() {
    let links = |all: &[(&str, &str, &str)]| rels(all);
    let slide_rels = "ppt/slides/_rels/slide1.xml.rels";
    let mut original = three();
    put(&mut original, "ppt/media/a.png", "a");
    put(
        &mut original,
        slide_rels,
        &links(&[("rId1", "image", "../media/a.png"), ("rId2", "theme", "../t.xml")]),
    );
    put(&mut original, "ppt/t.xml", "<t/>");
    let engine = engine().dropping("ppt/t.xml").turning(
        &format!("<Relationship Id=\"rId2\" Type=\"{R}/theme\" Target=\"../t.xml\"/>"),
        "",
    );
    let frame = "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"5\" name=\"Diagram 4\"/></p:nvGraphicFramePr><r:ids r:dm=\"rId3\"/></p:graphicFrame>";
    let edit = |parts: &mut Parts| {
        swap(
            parts,
            "ppt/slides/slide1.xml",
            "</p:spTree>",
            &format!("{frame}</p:spTree>"),
        );
        let all = [
            ("rId1", "image", "../media/a.png"),
            ("rId2", "diagramDrawing", "../diagrams/drawing1.xml"),
            ("rId3", "diagramData", "../diagrams/data1.xml"),
        ];
        put(parts, slide_rels, &links(&all));
        put(parts, "ppt/diagrams/data1.xml", &diagram("rId2"));
        put(parts, "ppt/diagrams/drawing1.xml", "<d/>");
    };
    let saved = engine.save(&original, edit);
    let got = unzip(&saved.bytes);
    let own = text_of(&got, slide_rels);
    let id = own.split("Id=\"").find(|r| r.contains("drawing1.xml")).unwrap();
    let id = id.split('"').next().unwrap();
    assert_ne!(id, "rId2");
    assert_eq!(text_of(&got, "ppt/diagrams/data1.xml"), diagram(id));
    assert!(
        own.contains("Id=\"rId2\" Type") && own.contains("../t.xml"),
        "{own}"
    );
}

#[test]
fn a_new_slide_brings_the_parts_below_it_and_shares_the_known_ones() {
    let all = slides(TEXTS);
    let mut original = three();
    put(&mut original, "ppt/slideLayouts/slideLayout1.xml", &layout("One"));
    put(&mut original, "ppt/media/image1.png", "old");
    let one = ("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml");
    let picture = |name: &'static str| ("rId2", "image", name);
    put(
        &mut original,
        "ppt/slides/_rels/slide1.xml.rels",
        &rels(&[one, picture("../media/image1.png")]),
    );
    let edit = |parts: &mut Parts| {
        put(
            parts,
            "ppt/slides/slide4.xml",
            &plain(&slide(&shape(2, "New", "brand new words"))),
        );
        let links = [
            one,
            picture("../media/image2.png"),
            ("rId3", "hyperlink", "https://new.example/"),
        ];
        put(parts, "ppt/slides/_rels/slide4.xml.rels", &rels(&links));
        put(parts, "ppt/media/image2.png", "old");
        put(parts, "ppt/media/image1.png", "new");
        put(
            parts,
            "ppt/slides/_rels/slide1.xml.rels",
            &rels(&[one, picture("../media/image2.png")]),
        );
        put(
            parts,
            "ppt/slides/_rels/slide4.xml.rels",
            &rels(&[one, picture("../media/image1.png"), links[2]]),
        );
        put(
            parts,
            MAIN,
            &deck(&[("256", "rId5"), ("257", "rId6"), ("258", "rId7"), ("259", "rId8")]),
        );
        let slides = [
            ("rId5", "slide", "slides/slide1.xml"),
            ("rId6", "slide", "slides/slide2.xml"),
            ("rId7", "slide", "slides/slide3.xml"),
            ("rId8", "slide", "slides/slide4.xml"),
        ];
        put(parts, LINKS, &rels(&slides));
    };
    let saved = engine().save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, "ppt/slides/slide1.xml"), all[0]);
    assert_eq!(text_of(&got, "ppt/media/image1.png"), "old");
    assert_eq!(text_of(&got, "ppt/media/image2.png"), "new");
    let links = [
        one,
        picture("../media/image2.png"),
        ("rId3", "hyperlink", "https://new.example/"),
    ];
    assert_eq!(
        text_of(&got, "ppt/slides/_rels/slide4.xml.rels").replace("standalone=\"yes\"", ""),
        {
            let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n";
            format!("{head}{}", rels(&links))
        }
    );
    assert!(!got.contains_key("ppt/slideLayouts/slideLayout2.xml"));
}

fn without_second(list: &str) -> String {
    let mut original = three();
    swap(
        &mut original,
        MAIN,
        "</p:presentation>",
        &format!("{list}</p:presentation>"),
    );
    let (start, end) = (list.split_at(12).0, list.split_at(list.len() - 12).1);
    let saved = engine().cutting(start, end).save(&original, |parts| {
        put(parts, MAIN, &deck(&[("256", "rId5"), ("258", "rId7")]));
        let links = [
            ("rId5", "slide", "slides/slide1.xml"),
            ("rId7", "slide", "slides/slide3.xml"),
        ];
        put(parts, LINKS, &rels(&links));
        parts.remove("ppt/slides/slide2.xml");
    });
    text_of(&unzip(&saved.bytes), MAIN).to_owned()
}

#[test]
fn a_deleted_slide_leaves_its_section_and_show() {
    let entry = |id: &str| format!("<s:sldId id=\"{id}\"/>");
    let sections = |all: &str| format!("<p:extLst><s:section xmlns:s=\"s\">{all}</s:section></p:extLst>");
    let got = without_second(&sections(&[entry("300"), entry("310"), entry("999")].concat()));
    assert!(
        got.contains(&sections(&[entry("300"), entry("999")].concat())),
        "{got}"
    );
    let show =
        "<p:custShowLst><p:sldLst><p:sld r:id=\"rId5\"/><p:sld r:id=\"rId6\"/></p:sldLst></p:custShowLst>";
    assert!(!without_second(show).contains("rId6"));
}

fn effect(number: u32, shape: u32, more: &str) -> String {
    let inner = number + 1;
    format!(
        "<p:par><p:cTn id=\"{number}\"><p:childTnLst><p:par><p:cTn id=\"{inner}\"/>{more}<p:tgtEl><p:spTgt spid=\"{shape}\"/>\
         </p:tgtEl></p:par></p:childTnLst></p:cTn></p:par>"
    )
}

fn animated(effects: &str) -> Parts {
    let timing = format!("<p:timing><p:tnLst><p:par><p:cTn id=\"1\"><p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>");
    let shapes = [shape(2, "A", "one"), shape(3, "B", "two")].concat();
    let sheet = slide(&shapes).replace(FORGOTTEN, &timing);
    with_main(
        MAIN,
        &[
            (MAIN, &deck(&[("256", "rId5")])),
            (LINKS, &rels(&[("rId5", "slide", "slides/slide1.xml")])),
            (SLIDE, &sheet),
        ],
    )
}

const SLIDE: &str = "ppt/slides/slide1.xml";

fn waits(number: u32) -> String {
    format!("<p:anim calcmode=\"lin\"/><p:tn val=\"{number}\"/>")
}

fn forgetful() -> Engine {
    Engine::default()
        .cutting("<p:anim calcmode", "/>")
        .cutting("<p:tn val", "/>")
}

#[test]
fn a_deleted_effect_leaves_the_others_as_they_were() {
    let original = animated(&[effect(2, 2, &waits(2)), effect(4, 3, &waits(4))].concat());
    let saved = forgetful().save(&original, |parts| {
        swap(parts, SLIDE, &shape(2, "A", "one"), "");
        swap(parts, SLIDE, &effect(2, 2, ""), "");
        swap(parts, SLIDE, &effect(4, 3, ""), &effect(2, 3, ""));
    });
    let got = text_of(&unzip(&saved.bytes), SLIDE).to_owned();
    assert!(got.contains(&effect(6, 3, &waits(6))), "{got}");
    let kinds = [(keep::Kind::Animations, 1), (keep::Kind::Formatting, 1)];
    assert_eq!(lost(&saved), kinds);
}

#[test]
fn an_effect_that_waits_for_one_elsewhere_is_named_when_it_goes() {
    let original = animated(&[effect(2, 2, ""), effect(4, 3, &waits(2))].concat());
    let saved = forgetful().save(&original, |parts| {
        swap(parts, SLIDE, &effect(2, 2, ""), "");
        swap(parts, SLIDE, &effect(4, 3, ""), &effect(2, 3, ""));
    });
    let got = text_of(&unzip(&saved.bytes), SLIDE).to_owned();
    assert!(!got.contains("p:tn val"), "{got}");
    let kinds = [(keep::Kind::Animations, 1), (keep::Kind::Formatting, 1)];
    assert_eq!(lost(&saved), kinds);
}

fn authors(name: &str) -> String {
    format!("<p:cmAuthorLst xmlns:p=\"{P}\"><p:cmAuthor id=\"0\" name=\"{name}\"/></p:cmAuthorLst>")
}

fn noting() -> Engine {
    engine().adding(MAIN, "commentAuthors", &authors("Me"))
}

#[test]
fn an_author_list_the_engine_adds_comes_only_with_a_comment() {
    let typed = |parts: &mut Parts| swap(parts, SLIDE, TEXTS[0], "other words");
    weaves(&noting(), &three(), typed, typed);
    let saved = noting().save(&three(), |parts| {
        let note = format!(
            "<p:cmLst xmlns:p=\"{P}\"><p:cm authorId=\"0\" idx=\"1\"><p:text>hm</p:text></p:cm></p:cmLst>"
        );
        put(parts, "ppt/comments/comment1.xml", &note);
        let links = rels(&[("rId1", "comments", "../comments/comment1.xml")]);
        put(parts, "ppt/slides/_rels/slide1.xml.rels", &links);
    });
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, "ppt/commentAuthors.xml"), authors("Me"));
}

#[test]
fn a_new_part_without_comments_brings_no_author_list() {
    let saved = noting().save(&three(), |parts| {
        put(parts, "ppt/slides/tag1.xml", "<tag a=\"1\"/>");
        let links = rels(&[("rId1", "tags", "tag1.xml")]);
        put(parts, "ppt/slides/_rels/slide1.xml.rels", &links);
    });
    let got = unzip(&saved.bytes);
    assert!(got.contains_key("ppt/slides/tag1.xml"));
    assert!(!got.contains_key("ppt/commentAuthors.xml"));
}

#[test]
fn slides_that_swap_places_swap_them_in_their_section_too() {
    let entry = |id: &str| format!("<s:sldId id=\"{id}\"/>");
    let sections = |all: &[&str]| {
        let all: String = all.iter().map(|id| entry(id)).collect();
        format!("<p:extLst><s:section xmlns:s=\"s\">{all}</s:section></p:extLst></p:presentation>")
    };
    let mut original = three();
    swap(
        &mut original,
        MAIN,
        "</p:presentation>",
        &sections(&["300", "310", "320"]),
    );
    let engine = (engine().turning("id=\"300\"", "id=\"256\""))
        .turning("id=\"310\"", "id=\"257\"")
        .turning("id=\"320\"", "id=\"258\"");
    let saved = engine.save(&original, |parts| {
        swap(
            parts,
            MAIN,
            &[entry("256"), entry("257")].concat(),
            &[entry("257"), entry("256")].concat(),
        );
    });
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(
        text_of(&got, MAIN).ends_with(&sections(&["310", "300", "320"])),
        "{}",
        text_of(&got, MAIN)
    );
}

#[test]
fn slides_that_change_places_under_the_same_names_keep_what_is_theirs() {
    let slides = ["ppt/slides/slide1.xml", "ppt/slides/slide3.xml"];
    let mut original = three();
    let own = |at: &str| format!("<p:extLst><p:own at=\"{at}\"/></p:extLst>");
    for name in slides {
        swap(&mut original, name, FORGOTTEN, &own(name));
    }
    let turned = |parts: &mut Parts| {
        let (first, last) = (parts[slides[0]].clone(), parts[slides[1]].clone());
        parts.insert(slides[0].to_owned(), last);
        parts.insert(slides[1].to_owned(), first);
    };
    let engine = Engine::new(&[FORGOTTEN, &own(slides[0]), &own(slides[1])]);
    let saved = engine.save(&original, turned);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(got[slides[0]], original[slides[0]]);
    assert_eq!(got[slides[1]], original[slides[1]]);
    let shown = [("320", "rId7"), ("310", "rId6"), ("300", "rId5")];
    let shown = shown
        .map(|(id, rel)| format!("<p:sldId id=\"{id}\" r:id=\"{rel}\"/>"))
        .concat();
    assert!(text_of(&got, MAIN).contains(&shown), "{}", text_of(&got, MAIN));
}

fn photos(ids: [u32; 3]) -> Parts {
    let mut parts = three();
    for (at, id) in ids.into_iter().enumerate() {
        let picture = format!(
            "<p:pic><p:nvPicPr><p:cNvPr id=\"{id}\" name=\"Picture 1\"/></p:nvPicPr>\
             <p:blipFill><a:blip r:embed=\"rId2\"/></p:blipFill></p:pic>"
        );
        let (at, file) = (at + 1, format!("../media/image{}.png", at + 1));
        put(&mut parts, &format!("ppt/slides/slide{at}.xml"), &slide(&picture));
        let links = rels(&[("rId2", "image", &file)]);
        put(
            &mut parts,
            &format!("ppt/slides/_rels/slide{at}.xml.rels"),
            &links,
        );
        put(
            &mut parts,
            &format!("ppt/media/image{at}.png"),
            &format!("photo {at}"),
        );
    }
    parts
}

#[test]
fn moved_slides_that_differ_in_their_photo_alone_keep_everything() {
    let engine = engine().telling_shapes_apart();
    for ids in [[2, 2, 2], [2, 3, 4], [3, 4, 2]] {
        for order in [[2, 1, 3], [1, 3, 2], [2, 3, 1], [3, 1, 2], [3, 2, 1]] {
            let original = photos(ids);
            let saved = engine.save(&original, |parts| {
                let before = parts.clone();
                for (at, from) in order.iter().enumerate() {
                    for (start, end) in [("slides/slide", ".xml"), ("slides/_rels/slide", ".xml.rels")] {
                        let from = text_of(&before, &format!("ppt/{start}{from}{end}"));
                        put(parts, &format!("ppt/{start}{}{end}", at + 1), from);
                    }
                }
            });
            let got = unzip(&saved.bytes);
            assert_eq!(
                (saved.how, lost(&saved)),
                (How::Woven, vec![]),
                "{ids:?} {order:?}"
            );
            assert_eq!(numbers(text_of(&got, MAIN)), order.map(|from| TAKEN[from - 1]));
            for (name, own) in original.iter().filter(|(name, _)| *name != MAIN) {
                assert_eq!(got.get(name), Some(own), "{name} {ids:?} {order:?}");
            }
        }
    }
}

#[test]
fn a_new_effect_names_its_shape_by_the_number_it_had() {
    let hidden = "<p:extLst><p:cNvPr id=\"90\"/></p:extLst>";
    let spoken = |text: &str| [shape(12, "A", "one"), shape(13, "B", text)].concat();
    let timed = |effects: &str| {
        format!("<p:timing><p:tnLst><p:par><p:cTn id=\"1\"><p:childTnLst>{effects}</p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>")
    };
    let whole = |text: &str, effects: &str| {
        let sheet = slide(&spoken(text)).replace(FORGOTTEN, &format!("{}{hidden}", timed(effects)));
        with_main(
            MAIN,
            &[
                (MAIN, &deck(&[("256", "rId5")])),
                (LINKS, &rels(&[("rId5", "slide", "slides/slide1.xml")])),
                (SLIDE, &sheet),
            ],
        )
    };
    let first = effect(2, 12, "");
    let engine = Engine::new(&[hidden])
        .turning("id=\"12\"", "id=\"2\"")
        .turning("id=\"13\"", "id=\"3\"");
    let original = whole("two", &first);
    let edit = |parts: &mut Parts| {
        let old = effect(2, 2, "");
        swap(parts, SLIDE, &old, &format!("{old}{}", effect(4, 3, "")));
        swap(parts, SLIDE, ">two<", ">other<");
    };
    let saved = engine.save(&original, edit);
    let got = unzip(&saved.bytes);
    let shapes = text_of(&got, SLIDE)
        .split("spid=\"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap());
    assert_eq!(shapes.collect::<Vec<_>>(), ["12", "13"]);
    assert_eq!(saved.how, How::Woven);
    assert!(text_of(&got, SLIDE).contains(&spoken("other")));
}

#[test]
fn a_new_diagram_finds_its_drawing_among_the_links_of_its_slide() {
    let slide_links = "ppt/slides/_rels/slide1.xml.rels";
    let picture = |id: &str| (id.to_owned(), "image", "../media/image1.png");
    let links = |all: &[(String, &'static str, &'static str)]| {
        let all: Vec<_> = all
            .iter()
            .map(|(id, kind, at)| (id.as_str(), *kind, *at))
            .collect();
        rels(&all)
    };
    let mut original = three();
    put(&mut original, "ppt/media/image1.png", "p");
    put(&mut original, slide_links, &links(&[picture("rId6")]));
    let shown = |id: &str| format!("<p:pic r:embed=\"{id}\"/></p:spTree>");
    swap(&mut original, SLIDE, "</p:spTree>", &shown("rId6"));
    let engine = engine().turning("r:embed=\"rId6\"", "r:embed=\"rId1\"").turning(
        "Id=\"rId6\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\"",
        "Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\"",
    );
    let data = |id: &str| format!("<d><e/><dataModelExt relId=\"{id}\"/></d>");
    let saved = engine.save(&original, |parts| {
        let all = [
            picture("rId1"),
            ("rId5".to_owned(), "diagramData", "../diagrams/data1.xml"),
            ("rId6".to_owned(), "diagramDrawing", "../diagrams/drawing1.xml"),
        ];
        put(parts, slide_links, &links(&all));
        put(parts, "ppt/diagrams/data1.xml", &data("rId6"));
        put(parts, "ppt/diagrams/drawing1.xml", "<drawn/>");
        let frame = "<p:frame r:dm=\"rId5\"/></p:spTree>";
        swap(parts, SLIDE, "</p:spTree>", frame);
    });
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, "ppt/diagrams/data1.xml"), data("rIdK1"));
    assert!(text_of(&got, slide_links).contains("Id=\"rIdK1\""));
}
