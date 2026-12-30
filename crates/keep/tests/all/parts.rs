// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use keep::{How, Kind};

const MAIN: &str = "word/document.xml";
const RELS: &str = "word/_rels/document.xml.rels";
const PARA: &str = "<w:p><w:r><w:t>a</w:t></w:r></w:p>";
const THEMED: &str = " w:themeColor=\"accent1\"";

fn linked(id: &str) -> String {
    format!("<w:p><w:hyperlink r:id=\"{id}\"><w:r><w:t>link</w:t></w:r></w:hyperlink></w:p>")
}

fn picture(id: &str) -> String {
    format!("<w:p><w:r><w:drawing><w:blip r:embed=\"{id}\"/></w:drawing></w:r></w:p>")
}

fn with_rels(body: &str, links: &[(&str, &str, &str)], more: &[(&str, &str)]) -> Parts {
    let (main, links) = (document(body), rels(links));
    let mut parts = vec![(MAIN, main.as_str()), (RELS, links.as_str())];
    parts.extend(more);
    with_main(MAIN, &parts)
}

fn styles(more: &str) -> String {
    format!(
        "<w:styles xmlns:w=\"{W}\"><w:style w:type=\"paragraph\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/>\
         <w:rPr><w:color w:val=\"1\"{THEMED}/></w:rPr></w:style>{more}</w:styles>"
    )
}

fn main_of(parts: &Parts) -> String {
    text_of(parts, MAIN).to_string()
}

#[test]
fn parts_the_engine_drops_survive_an_edit() {
    let links = [
        ("rId7", "vbaProject", "vbaProject.bin"),
        ("rId8", "theme", "theme/theme1.xml"),
    ];
    let more = [
        ("word/vbaProject.bin", "macros"),
        ("word/theme/theme1.xml", "<t a=\"1\"/>"),
    ];
    let original = with_rels(PARA, &links, &more);
    let engine = Engine::default()
        .dropping("word/vbaProject.bin")
        .dropping("word/theme/theme1.xml")
        .dropping(RELS);
    let edit = |parts: &mut Parts| swap(parts, MAIN, "<w:t>a<", "<w:t xml:space=\"preserve\">b<");
    weaves(&engine, &original, edit, edit);
}

#[test]
fn a_new_link_gets_a_free_id_and_leaves_the_old_one_alone() {
    let original = with_rels(
        &format!("{}{PARA}", linked("rId5")),
        &[("rId5", "hyperlink", "https://old.example/")],
        &[],
    );
    let engine = Engine::default().turning("rId5", "rId1");
    let edit = |parts: &mut Parts| {
        swap(parts, MAIN, PARA, &linked("rId5"));
        put(
            parts,
            RELS,
            &rels(&[
                ("rId1", "hyperlink", "https://old.example/"),
                ("rId5", "hyperlink", "https://new.example/"),
            ]),
        );
    };
    let saved = engine.save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    let main = main_of(&got);
    assert!(main.contains(&linked("rId5")), "{main}");
    assert!(main.contains("<w:hyperlink r:id=\"rIdK1\">"), "{main}");
    let links = text_of(&got, RELS);
    assert!(links.contains("Id=\"rId5\" Type"), "{links}");
    assert!(links.contains("Id=\"rIdK1\""), "{links}");
    assert_eq!(links.matches("new.example").count(), 1);
    assert_eq!(links.matches("TargetMode=\"External\"").count(), 2);
}

#[test]
fn a_new_picture_never_overwrites_one_with_the_same_name() {
    let original = with_rels(
        &format!("{}{PARA}", picture("rId1")),
        &[("rId1", "image", "media/image1.png")],
        &[("word/media/image1.png", "old")],
    );
    let engine = Engine::default().turning("rId1", "rId9");
    let edit = |parts: &mut Parts| {
        swap(parts, MAIN, PARA, &picture("rId1"));
        put(
            parts,
            RELS,
            &rels(&[
                ("rId9", "image", "media/image2.png"),
                ("rId1", "image", "media/image1.png"),
            ]),
        );
        put(parts, "word/media/image2.png", "old");
        put(parts, "word/media/image1.png", "new");
    };
    let saved = engine.save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, "word/media/image1.png"), "old");
    assert_eq!(text_of(&got, "word/media/image2.png"), "new");
    assert!(text_of(&got, RELS).contains("Target=\"media/image2.png\""));
    assert_eq!(lost(&saved), vec![]);
}

#[test]
fn a_deleted_picture_takes_its_file_along() {
    let original = with_rels(
        &format!("{}{PARA}", picture("rId1")),
        &[
            ("rId1", "image", "media/image1.png"),
            ("rId2", "theme", "theme1.xml"),
        ],
        &[("word/media/image1.png", "old"), ("word/theme1.xml", "<t/>")],
    );
    let link = format!("<Relationship Id=\"rId2\" Type=\"{R}/theme\" Target=\"theme1.xml\"/>");
    let engine = Engine::new(&[&link]).dropping("word/theme1.xml");
    let edit = |parts: &mut Parts| {
        swap(parts, MAIN, &picture("rId1"), "");
        put(parts, RELS, &rels(&[]));
        parts.remove("word/media/image1.png");
    };
    let saved = engine.save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert!(!got.contains_key("word/media/image1.png"));
    assert!(got.contains_key("word/theme1.xml"));
    assert_eq!(text_of(&got, RELS), rels(&[("rId2", "theme", "theme1.xml")]));
    assert_eq!(lost(&saved), vec![]);
}

#[test]
fn a_changed_picture_is_replaced_in_place() {
    let original = with_rels(
        &picture("rId1"),
        &[("rId1", "image", "media/image1.png")],
        &[("word/media/image1.png", "old")],
    );
    let edit = |parts: &mut Parts| put(parts, "word/media/image1.png", "new");
    weaves(&Engine::default(), &original, edit, edit);
}

#[test]
fn a_new_style_is_added_to_the_originals_own_list() {
    let original = with_rels(
        PARA,
        &[("rId1", "styles", "styles.xml")],
        &[("word/styles.xml", &styles(""))],
    );
    let new = "<w:style w:type=\"paragraph\" w:styleId=\"Loud\"><w:name w:val=\"Loud\"/><w:basedOn w:val=\"Normal\"/></w:style>";
    let edit = |parts: &mut Parts| {
        swap(
            parts,
            MAIN,
            "<w:p>",
            "<w:p><w:pPr><w:pStyle w:val=\"Loud\"/></w:pPr>",
        );
        swap(
            parts,
            "word/styles.xml",
            "</w:styles>",
            &format!("{new}</w:styles>"),
        );
    };
    weaves(&Engine::new(&[THEMED]), &original, edit, edit);
}

#[test]
fn a_style_only_the_edit_uses_is_brought_along_with_the_one_below_it() {
    let original = with_rels(
        PARA,
        &[("rId1", "styles", "styles.xml")],
        &[("word/styles.xml", &styles(""))],
    );
    let base = "<w:style w:type=\"paragraph\" w:styleId=\"Base\"><w:name w:val=\"Base\"/></w:style>";
    let loud = "<w:style w:type=\"paragraph\" w:styleId=\"Loud\"><w:name w:val=\"Loud\"/><w:basedOn w:val=\"Base\"/></w:style>";
    let engine = Engine::new(&[THEMED]).turning("</w:styles>", &format!("{base}{loud}</w:styles>"));
    let edit = |parts: &mut Parts| {
        swap(
            parts,
            MAIN,
            "<w:p>",
            "<w:p><w:pPr><w:pStyle w:val=\"Loud\"/></w:pPr>",
        );
    };
    let saved = engine.save(&original, edit);
    let got = unzip(&saved.bytes);
    let list = text_of(&got, "word/styles.xml");
    assert_eq!(list.matches("w:styleId=\"Base\"").count(), 1, "{list}");
    assert_eq!(list.matches("w:styleId=\"Loud\"").count(), 1, "{list}");
    assert!(list.contains(THEMED), "{list}");
}

#[test]
fn a_file_without_styles_gets_the_engines_when_the_edit_needs_one() {
    let original = word(PARA);
    let engine = Engine::default();
    let edit = |parts: &mut Parts| {
        swap(
            parts,
            MAIN,
            "<w:p>",
            "<w:p><w:pPr><w:pStyle w:val=\"Normal\"/></w:pPr>",
        );
        put(parts, RELS, &rels(&[("rId1", "styles", "styles.xml")]));
        put(parts, "word/styles.xml", &styles(""));
    };
    let saved = engine.save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, "word/styles.xml"), styles(""));
    assert!(text_of(&got, RELS).contains("Target=\"styles.xml\""));
}

fn notes(all: &str) -> String {
    format!("<w:footnotes xmlns:w=\"{W}\"><w:footnote w:type=\"separator\" w:id=\"-1\"><w:p/></w:footnote>{all}</w:footnotes>")
}

fn note(id: &str, text: &str) -> String {
    format!("<w:footnote w:id=\"{id}\"><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:footnote>")
}

fn mark(id: &str) -> String {
    format!("<w:p><w:r><w:footnoteReference w:id=\"{id}\"/></w:r></w:p>")
}

#[test]
fn a_new_footnote_before_an_old_one_keeps_every_mark_on_its_own_note() {
    let original = with_rels(
        &format!("{PARA}{}", mark("1")),
        &[("rId1", "footnotes", "footnotes.xml")],
        &[("word/footnotes.xml", &notes(&note("1", "the old note")))],
    );
    let edit = |parts: &mut Parts| {
        swap(parts, MAIN, &mark("1"), &mark("2"));
        swap(parts, MAIN, PARA, &mark("1"));
        let both = format!("{}{}", note("1", "something new"), note("2", "the old note"));
        put(parts, "word/footnotes.xml", &notes(&both));
    };
    let saved = Engine::default().save(&original, edit);
    let got = unzip(&saved.bytes);
    let (main, list) = (main_of(&got), text_of(&got, "word/footnotes.xml"));
    let both = format!("{}{}", note("2", "something new"), note("1", "the old note"));
    assert_eq!(list, notes(&both));
    assert!(main.contains(&format!("{}{}", mark("2"), mark("1"))), "{main}");
}

#[test]
fn a_new_header_comes_with_its_own_part_and_type() {
    let original = word(PARA);
    let header = format!("<w:hdr xmlns:w=\"{W}\">{PARA}</w:hdr>");
    let edit = |parts: &mut Parts| {
        let link = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId1\"/></w:sectPr>";
        swap(parts, MAIN, "<w:sectPr/>", link);
        put(parts, RELS, &rels(&[("rId1", "header", "header1.xml")]));
        put(parts, "word/header1.xml", &header);
        let kind = "<Override PartName=\"/word/header1.xml\" ContentType=\"test/header\"/></Types>";
        swap(parts, "[Content_Types].xml", "</Types>", kind);
    };
    let saved = Engine::default().save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, "word/header1.xml"), header);
    let types = text_of(&got, "[Content_Types].xml");
    assert_eq!(
        types
            .matches("PartName=\"/word/header1.xml\" ContentType=\"test/header\"")
            .count(),
        1
    );
}

#[test]
fn an_edit_in_one_header_leaves_the_other_alone() {
    let header = |text: &str| {
        format!("<w:hdr xmlns:w=\"{W}\"><w:p w:rsidR=\"1\"><w:r><w:t>{text}</w:t></w:r></w:p></w:hdr>")
    };
    let sections = "<w:p><w:pPr><w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId2\"/></w:sectPr></w:pPr></w:p>\
                    <w:p><w:pPr><w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId1\"/></w:sectPr></w:pPr></w:p>";
    let original = with_rels(
        sections,
        &[
            ("rId1", "header", "header9.xml"),
            ("rId2", "header", "header4.xml"),
        ],
        &[
            ("word/header9.xml", &header("second")),
            ("word/header4.xml", &header("first")),
        ],
    );
    let engine = Engine::new(&[" w:rsidR=\"1\""]);
    weaves(
        &engine,
        &original,
        |parts| swap(parts, "word/header4.xml", ">first<", ">1st<"),
        |parts| {
            swap(
                parts,
                "word/header4.xml",
                ">first<",
                " xml:space=\"preserve\">1st<",
            )
        },
    );
}

#[test]
fn a_signature_goes_and_is_named_as_lost() {
    let sign = "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin";
    let mut original = word(PARA);
    let link = format!("<Relationship Id=\"rId9\" Type=\"{sign}\" Target=\"_xmlsignatures/origin.sigs\"/>");
    swap(
        &mut original,
        "_rels/.rels",
        "</Relationships>",
        &format!("{link}</Relationships>"),
    );
    put(&mut original, "_xmlsignatures/origin.sigs", "");
    put(
        &mut original,
        "_xmlsignatures/_rels/origin.sigs.rels",
        &rels(&[("rId1", "signature", "sig1.xml")]),
    );
    put(&mut original, "_xmlsignatures/sig1.xml", "<Signature/>");
    let dropping = Engine::new(&[&link])
        .dropping("_xmlsignatures/sig1.xml")
        .dropping("_xmlsignatures/_rels/origin.sigs.rels")
        .dropping("_xmlsignatures/origin.sigs");
    for engine in [dropping, Engine::default()] {
        let saved = engine.save(&original, |parts| swap(parts, MAIN, ">a<", ">b<"));
        let got = unzip(&saved.bytes);
        assert!(got.keys().all(|name| !name.contains("signatures")));
        assert!(!text_of(&got, "_rels/.rels").contains("signature"));
        assert_eq!(saved.how, How::Woven);
        assert_eq!(lost(&saved), vec![(Kind::Signatures, 1)]);
    }
}

#[test]
fn a_part_for_new_comments_is_linked_once() {
    let original = word(PARA);
    let comments = format!(
        "<w:comments xmlns:w=\"{W}\"><w:comment w:id=\"0\" w:author=\"A\"><w:p/></w:comment></w:comments>"
    );
    let edit = |parts: &mut Parts| {
        let marked = "<w:p><w:r><w:t>a</w:t></w:r><w:r><w:commentReference w:id=\"0\"/></w:r></w:p>";
        swap(parts, MAIN, PARA, marked);
        put(parts, RELS, &rels(&[("rId1", "comments", "comments.xml")]));
        put(parts, "word/comments.xml", &comments);
    };
    let saved = Engine::default().save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, "word/comments.xml"), comments);
    assert_eq!(text_of(&got, RELS).matches("comments.xml").count(), 1);
    assert_eq!(lost(&saved), vec![]);
}

#[test]
fn the_engines_own_extra_styles_may_be_missing_but_never_one_in_use() {
    let extra = "<w:style w:type=\"paragraph\" w:styleId=\"Extra\"><w:name w:val=\"Extra\"/></w:style>";
    let links = [("rId1", "styles", "styles.xml")];
    let original = with_rels(PARA, &links, &[("word/styles.xml", &styles(""))]);
    let first = zip(&original);
    let mut shown = original.clone();
    swap(
        &mut shown,
        "word/styles.xml",
        "</w:styles>",
        &format!("{extra}</w:styles>"),
    );
    let edited = |text: &str| {
        let mut new = shown.clone();
        swap(&mut new, MAIN, "<w:t>a</w:t>", text);
        zip(&new)
    };
    let reopen = |bytes: &[u8]| {
        let mut parts = unzip(bytes);
        if bytes == first {
            parts = shown.clone();
        }
        Some(zip(&parts))
    };
    let saved = keep::save(
        &first,
        edited("<w:t xml:space=\"preserve\">b</w:t>"),
        usize::MAX,
        &reopen,
    );
    assert_eq!(saved.how, How::Woven);
    assert!(!text_of(&unzip(&saved.bytes), "word/styles.xml").contains("Extra"));
    let hidden = edited("<w:t xml:space=\"preserve\">b</w:t><w:odd w:val=\"Extra\"/>");
    let saved = keep::save(&first, hidden, usize::MAX, &reopen);
    assert_eq!(saved.how, How::EngineOnly);
}

#[test]
fn a_footnote_with_changed_words_stays_the_same_note() {
    let odd = |xml: String| xml.replacen("<w:p>", "<w:p w:odd=\"1\">", 1);
    let both = |text: &str| {
        format!(
            "{}{}",
            odd(note("4", text)),
            odd(note("9", "another one entirely"))
        )
    };
    let original = with_rels(
        &format!("{}{}", mark("4"), mark("9")),
        &[("rId1", "footnotes", "footnotes.xml")],
        &[("word/footnotes.xml", &notes(&both("words of the first note")))],
    );
    let engine = Engine::new(&[" w:odd=\"1\""])
        .turning("w:id=\"4\"", "w:id=\"1\"")
        .turning("w:id=\"9\"", "w:id=\"2\"");
    weaves(
        &engine,
        &original,
        |parts| swap(parts, "word/footnotes.xml", "first note", "very first note"),
        |parts| {
            let new =
                both("words of the first note").replace("<w:t>words", "<w:t xml:space=\"preserve\">words");
            put(
                parts,
                "word/footnotes.xml",
                &notes(&new.replace("first note", "very first note")),
            );
        },
    );
}

#[test]
fn floating_pictures_are_as_high_as_the_edit_left_them() {
    let float = |id: u32, name: u32, height: u32| {
        format!("<w:p><w:r><w:drawing><wp:anchor xmlns:wp=\"wp\" relativeHeight=\"{height}\"><wp:docPr id=\"{id}\" name=\"Picture {name}\"/></wp:anchor></w:drawing></w:r></w:p>")
    };
    let all = |first: u32, more: &str| format!("{}{}{more}", float(7, 7, first), float(9, 9, 40));
    let engine = Engine::default()
        .turning("id=\"7\"", "id=\"1\"")
        .turning("id=\"9\"", "id=\"2\"");
    let raised = |parts: &mut Parts| swap(parts, MAIN, "Height=\"30\"", "Height=\"50\"");
    let original = word(&all(30, PARA));
    weaves(&engine, &original, raised, raised);
    let added = |parts: &mut Parts| swap(parts, MAIN, PARA, &float(3, 3, 35));
    weaves(&engine, &original, added, added);
}

#[test]
fn a_copied_paragraph_is_no_second_paragraph_of_the_same_id() {
    let old = "<w:p w:paraId=\"00AA\" w:odd=\"1\"><w:r><w:t>first of all</w:t></w:r></w:p>";
    let shown = old.replace(" w:paraId=\"00AA\" w:odd=\"1\"", "");
    let engine = Engine::new(&[" w:paraId=\"00AA\"", " w:odd=\"1\""]);
    let edit = |parts: &mut Parts| swap(parts, MAIN, "<w:sectPr/>", &format!("{shown}<w:sectPr/>"));
    let copy = old.replace(" w:paraId=\"00AA\"", " ");
    weaves(&engine, &word(&format!("{old}{PARA}")), edit, |parts| {
        swap(parts, MAIN, "<w:sectPr/>", &format!("{copy}<w:sectPr/>"))
    });
}

#[test]
fn a_new_part_with_links_is_typed_where_only_single_names_were() {
    let mut original = word(PARA);
    let default = "<Default Extension=\"rels\" ContentType=\"test/rels\"/>";
    let named = "<Override PartName=\"/_rels/.rels\" ContentType=\"test/rels\"/>";
    swap(&mut original, "[Content_Types].xml", default, named);
    let saved = Engine::default().save(&original, |parts| {
        put(parts, RELS, &rels(&[("rId1", "header", "header1.xml")]));
        put(parts, "word/header1.xml", &format!("<w:hdr xmlns:w=\"{W}\"/>"));
        let header = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId1\"/></w:sectPr>";
        swap(parts, MAIN, "<w:sectPr/>", header);
    });
    let types = text_of(&unzip(&saved.bytes), "[Content_Types].xml").to_string();
    assert!(types.contains("<Default Extension=\"rels\""), "{types}");
}

fn numbering(ids: &[u32]) -> String {
    let own = |id: &u32| format!("<w:abstractNum w:abstractNumId=\"{id}\"/>");
    let all: String = ids.iter().map(own).collect();
    format!("<w:numbering xmlns:w=\"{W}\">{all}</w:numbering>")
}

#[test]
fn an_unused_part_that_gives_way_to_a_new_one_is_named() {
    const LIST: &str = "word/numbering.xml";
    let links = [("rId1", "numbering", "numbering.xml")];
    let original = with_rels(PARA, &links, &[(LIST, &numbering(&[7, 8]))]);
    let engine = Engine::default().dropping(LIST).dropping(RELS);
    let listed = "<w:p><w:pPr><w:numPr><w:numId w:val=\"1\"/></w:numPr></w:pPr></w:p>";
    let edited = with_rels(listed, &links, &[(LIST, &numbering(&[1]))]);
    let reopen = |bytes: &[u8]| {
        let parts = unzip(bytes);
        let used = text_of(&parts, MAIN).contains("numId");
        Some(zip(&if used { parts } else { engine.resave(&parts) }))
    };
    let saved = keep::save(&zip(&original), zip(&edited), usize::MAX, &reopen);
    assert_eq!(text_of(&unzip(&saved.bytes), LIST), numbering(&[1]));
    assert_eq!(lost(&saved), vec![(keep::Kind::Formatting, 1)]);
}

#[test]
fn what_the_engine_always_adds_stays_out_until_it_is_edited() {
    let engine = Engine::default().adding(MAIN, "extra", "<a>1</a>");
    let original = word(PARA);
    let typed = |parts: &mut Parts| swap(parts, MAIN, "<w:t>a<", "<w:t xml:space=\"preserve\">b<");
    weaves(&engine, &original, typed, typed);
    let saved = engine.save(&original, |parts| swap(parts, "word/extra.xml", ">1<", ">2<"));
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, "word/extra.xml"), "<a>2</a>");
    assert_eq!(text_of(&got, MAIN), document(PARA));
}

#[test]
fn styles_the_engine_adds_come_only_with_a_look_that_needs_them() {
    let engine = Engine::default().adding(MAIN, "styles", &styles(""));
    let original = word(PARA);
    let typed = |parts: &mut Parts| swap(parts, MAIN, "<w:t>a<", "<w:t xml:space=\"preserve\">b<");
    weaves(&engine, &original, typed, typed);
}

fn with_styles(all: &str) -> Parts {
    let list = format!("<w:styles xmlns:w=\"{W}\">{all}</w:styles>");
    let links = [("rId1", "styles", "styles.xml")];
    with_rels(PARA, &links, &[("word/styles.xml", &list)])
}

#[test]
fn a_new_style_finds_the_one_below_it_under_its_own_name() {
    let named = |id: &str, name: &str, base: &str| {
        format!("<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>{base}</w:style>")
    };
    let based = |on: &str| format!("<w:basedOn w:val=\"{on}\"/><w:next w:val=\"{on}\"/>");
    let used = |parts: &mut Parts| {
        let look = "<w:p><w:pPr><w:pStyle w:val=\"Mine\"/></w:pPr>";
        swap(parts, MAIN, "<w:p>", look);
    };
    let original = with_styles(&named("Rubrik", "Title", ""));
    let new = format!("{}</w:styles>", named("Mine", "Mine", &based("Title")));
    let wanted = [
        named("Rubrik", "Title", ""),
        named("Mine", "Mine", &based("Rubrik")),
    ]
    .concat();
    let engine = Engine::default().turning("\"Rubrik\"", "\"Title\"");
    let saved = engine.save(&original, |parts| {
        swap(parts, "word/styles.xml", "</w:styles>", &new);
        used(parts);
    });
    let added = |saved: &keep::Saved| {
        assert_eq!(saved.how, How::Woven);
        let got = unzip(&saved.bytes);
        assert_eq!(got["word/styles.xml"], with_styles(&wanted)["word/styles.xml"]);
    };
    added(&saved);
    let once = "<w:name w:val=\"Title\"/></w:style></w:styles>";
    let always = engine.turning(once, &once.replace("</w:styles>", &new));
    added(&always.save(&original, used));
}

#[test]
fn a_new_header_keeps_its_own_drawing_numbers() {
    let drawing = |id: u32| {
        format!(
            "<w:p><w:r><w:drawing><inline><docPr id=\"{id}\" name=\"P\"/></inline></w:drawing></w:r></w:p>"
        )
    };
    let header = format!("<w:hdr xmlns:w=\"{W}\">{}</w:hdr>", drawing(1));
    let original = word(&format!("{}{PARA}", drawing(1)));
    let saved = Engine::default().save(&original, |parts| {
        put(parts, RELS, &rels(&[("rId1", "header", "header1.xml")]));
        put(parts, "word/header1.xml", &header);
        let reference = "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId1\"/></w:sectPr>";
        swap(parts, MAIN, "<w:sectPr/>", reference);
        swap(parts, MAIN, ">a<", ">b<");
    });
    assert_eq!(text_of(&unzip(&saved.bytes), "word/header1.xml"), header);
}

#[test]
fn a_picture_used_again_needs_no_second_link() {
    let original = with_rels(
        &format!("{}{PARA}", picture("rId1")),
        &[("rId1", "image", "media/image1.png")],
        &[("word/media/image1.png", "old")],
    );
    let engine = Engine::default()
        .turning("rId1", "rId9")
        .turning("\"media/", "\"/word/media/");
    let edit = |parts: &mut Parts| swap(parts, MAIN, PARA, &picture("rId9"));
    let saved = engine.save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(saved.how, How::Woven);
    assert_eq!(text_of(&got, RELS), text_of(&original, RELS));
    assert_eq!(text_of(&got, MAIN), document(&picture("rId1").repeat(2)));
}

#[test]
fn a_part_the_engine_drops_is_filled_anew_when_it_can_only_be_there_once() {
    const NOTES: &str = "word/footnotes.xml";
    let link = [("rId1", "footnotes", "footnotes.xml")];
    let original = with_rels(PARA, &link, &[(NOTES, "<old/>")]);
    let engine = Engine::default().dropping(NOTES).dropping(RELS);
    let saved = engine.save(&original, |parts| {
        put(parts, RELS, &rels(&[("rId7", "footnotes", "notes.xml")]));
        put(parts, "word/notes.xml", "<new/>");
        swap(parts, MAIN, "<w:t>a<", "<w:t xml:space=\"preserve\">b<");
    });
    let mut wanted = original.clone();
    put(&mut wanted, NOTES, "<new/>");
    swap(&mut wanted, MAIN, "<w:t>a<", "<w:t xml:space=\"preserve\">b<");
    let got = unzip(&saved.bytes);
    assert_eq!(text_of(&got, NOTES), "<new/>");
    assert_eq!(text_of(&got, RELS), text_of(&original, RELS));
    assert_eq!(got.keys().collect::<Vec<_>>(), wanted.keys().collect::<Vec<_>>());
    assert_eq!(lost(&saved), vec![(keep::Kind::Formatting, 1)]);
}

#[test]
fn an_edit_two_links_behind_the_original_is_never_called_untouched() {
    let engine = Engine::default()
        .adding(MAIN, "extra", "<a/>")
        .adding("word/extra.xml", "deep", "<b>1</b>");
    let saved = engine.save(&word(PARA), |parts| swap(parts, "word/deep.xml", ">1<", ">2<"));
    assert_eq!(text_of(&unzip(&saved.bytes), "word/deep.xml"), "<b>2</b>");
    assert_eq!(saved.how, How::EngineOnly);
}

#[test]
fn a_list_of_links_that_was_empty_takes_the_first_one() {
    let mut original = with_rels(PARA, &[], &[]);
    let open = rels(&[]).replace("></Relationships>", "/>");
    put(&mut original, RELS, &open);
    let saved = Engine::default().save(&original, |parts| {
        put(
            parts,
            RELS,
            &rels(&[("rId1", "hyperlink", "https://new.example/")]),
        );
        swap(
            parts,
            MAIN,
            "<w:sectPr/>",
            &format!("{}<w:sectPr/>", linked("rId1")),
        );
    });
    let got = unzip(&saved.bytes);
    let wanted = text_of(&got, MAIN).contains("r:id=\"rId1\"");
    assert_eq!((saved.how, wanted), (How::Woven, true));
    assert_eq!(
        text_of(&got, RELS),
        rels(&[("rId1", "hyperlink", "https://new.example/")])
    );
}
