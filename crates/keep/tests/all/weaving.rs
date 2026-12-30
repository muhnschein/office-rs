// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use keep::How;

const MAIN: &str = "word/document.xml";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";
const PLAIN: &str = "<w:p><w:r><w:t>a</w:t></w:r></w:p>";

fn boxed(text: &str, extra: &str) -> String {
    format!("<w:drawing><w:box w:cx=\"5\"{extra}/><w:txbxContent><w:p><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p></w:txbxContent></w:drawing>")
}

fn either(choice: &str) -> String {
    format!(
        "<mc:AlternateContent xmlns:mc=\"{MC}\"><mc:Choice Requires=\"w\">{choice}</mc:Choice>\
         <mc:Fallback><w:pict/></mc:Fallback></mc:AlternateContent>"
    )
}

#[test]
fn a_text_box_keeps_its_wrapping_but_not_the_old_picture_of_it() {
    let original = word(&format!(
        "<w:p><w:r>{}</w:r></w:p>",
        either(&boxed("in", " w:odd=\"1\""))
    ));
    let engine = Engine::default().turning(&either(&boxed("in", " w:odd=\"1\"")), &boxed("in", ""));
    let reopened = engine.turning(
        &either(&boxed("out", " w:odd=\"1\"")).replace("<mc:Fallback><w:pict/></mc:Fallback>", ""),
        &boxed("out", ""),
    );
    let saved = reopened.save(&original, |parts| swap(parts, MAIN, ">in<", ">out<"));
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    assert!(text.contains(" w:odd=\"1\"/>"), "{text}");
    assert!(text.contains("<mc:Choice Requires=\"w\"><w:drawing>"), "{text}");
    assert!(text.contains(">out<"), "{text}");
    assert!(!text.contains("Fallback"), "{text}");
}

#[test]
fn a_run_beside_an_untouched_text_box_leaves_its_fallback() {
    let both = either(&boxed("in", " w:odd=\"1\""));
    let original = format!("<w:p><w:r>{both}</w:r></w:p>{PLAIN}");
    let engine = Engine::default().turning(&both, &boxed("in", ""));
    let edit = ("<w:t>a</w:t>", "<w:t xml:space=\"preserve\">b</w:t>");
    body(&engine, &original, edit, edit);
}

fn marked(root: &str, body: &str) -> Parts {
    let mut parts = word(body);
    swap(&mut parts, MAIN, "<w:document ", &format!("<w:document {root}"));
    parts
}

#[test]
fn a_newer_attribute_is_declared_once_and_ignorable() {
    let root = format!("xmlns:mc=\"{MC}\" xmlns:w9=\"nine\" mc:Ignorable=\"w9\" ");
    let original = marked(
        &root,
        "<w:p><w:pPr><w:x/></w:pPr></w:p><w:p><w:pPr><w:y/></w:pPr></w:p>",
    );
    let engine = Engine::default()
        .turning("mc:Ignorable=\"w9 w14\"", "mc:Ignorable=\"w14\"")
        .turning(
            "mc:Ignorable=\"w9\"",
            &format!("mc:Ignorable=\"w14\" xmlns:w14=\"{W14}\""),
        );
    let edit = |parts: &mut Parts| {
        swap(parts, MAIN, "<w:x/>", "<w:x w14:n=\"1\"/>");
        swap(parts, MAIN, "<w:y/>", "<w:y w14:n=\"2\"/>");
    };
    let saved = engine.save(&original, edit);
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    assert_eq!(text.matches("xmlns:w14=").count(), 1, "{text}");
    assert!(text.contains(" mc:Ignorable=\"w9 w14\""), "{text}");
    assert!(text.contains("xmlns:w9=\"nine\""), "{text}");
    assert!(
        text.contains("<w:x w14:n=\"1\"/>") && text.contains("<w:y w14:n=\"2\"/>"),
        "{text}"
    );
}

#[test]
fn a_prefix_that_means_something_else_is_bound_where_it_is_used() {
    let original = marked("xmlns:x=\"old\" ", "<w:p><w:pPr><w:x x:a=\"1\"/></w:pPr></w:p>");
    let engine = Engine::default()
        .turning("xmlns:x=\"old\"", "xmlns:x=\"new\"")
        .turning(" x:a=\"1\"", "");
    let edit = |parts: &mut Parts| {
        swap(
            parts,
            MAIN,
            "<w:sectPr/>",
            "<w:p><w:pPr><x:y/></w:pPr></w:p><w:sectPr/>",
        );
    };
    let saved = engine.save(&original, edit);
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    assert!(
        text.contains("<x:y/>") && text.contains("<w:p xmlns:x=\"new\"><w:pPr>"),
        "{text}"
    );
    assert!(text.contains("xmlns:x=\"old\""), "{text}");
    assert!(text.contains("<w:x x:a=\"1\"/>"), "{text}");
}

#[test]
fn a_changed_property_part_is_edited_word_by_word() {
    let core = |title: &str, more: &str| {
        format!("<cp:core xmlns:cp=\"c\" xmlns:dc=\"d\">{more}<dc:title{title}</cp:core>")
    };
    let mut original = word(PLAIN);
    let link =
        format!("<Relationship Id=\"rId2\" Type=\"{R}/core-properties\" Target=\"docProps/core.xml\"/>");
    swap(
        &mut original,
        "_rels/.rels",
        "</Relationships>",
        &format!("{link}</Relationships>"),
    );
    let status = "<cp:status>final</cp:status>";
    let engine = Engine::new(&[status]);
    for (old, new, wish) in [
        (">Old</dc:title>", ">New</dc:title>", ">New</dc:title>"),
        ("/>", ">New</dc:title>", ">New</dc:title>"),
        (
            ">Old</dc:title>",
            " xml:space=\"preserve\"> New</dc:title>",
            " xml:space=\"preserve\"> New</dc:title>",
        ),
        (">Old</dc:title>", "> New</dc:title>", "> New</dc:title>"),
    ] {
        put(&mut original, "docProps/core.xml", &core(old, status));
        weaves(
            &engine,
            &original,
            |parts| put(parts, "docProps/core.xml", &core(new, "")),
            |parts| put(parts, "docProps/core.xml", &core(wish, status)),
        );
    }
}

fn styled(properties: &str) -> String {
    format!("<w:p><w:pPr>{properties}</w:pPr><w:r><w:t>a</w:t></w:r></w:p>")
}

#[test]
fn a_changed_value_drops_only_what_would_overrule_it() {
    for (old, forgets, edit, wish) in [
        (
            "w:before=\"1\" w:beforeLines=\"2\" w:afterLines=\"3\" w:after=\"4\"",
            vec![" w:beforeLines=\"2\"", " w:afterLines=\"3\""],
            ("w:before=\"1\"", "w:before=\"9\""),
            "w:before=\"9\"  w:afterLines=\"3\" w:after=\"4\"",
        ),
        (
            "w:left=\"1\" w:leftChars=\"2\" w:rightChars=\"3\"",
            vec![" w:leftChars=\"2\"", " w:rightChars=\"3\""],
            ("w:left=\"1\"", "w:left=\"9\""),
            "w:left=\"9\"  w:rightChars=\"3\"",
        ),
        (
            "w:line=\"1\" w:beforeLines=\"2\"",
            vec![" w:beforeLines=\"2\""],
            ("w:line=\"1\"", "w:line=\"9\""),
            "w:line=\"9\" w:beforeLines=\"2\"",
        ),
    ] {
        let original = styled(&format!("<w:spacing {old}/>"));
        body(&Engine::new(&forgets), &original, edit, (old, wish));
    }
}

#[test]
fn a_dropped_attribute_goes_and_an_unknown_one_stays() {
    let original = styled("<w:ind w:left=\"1\" w:odd=\"2\" w:right=\"3\"/>");
    let engine = Engine::new(&[" w:odd=\"2\""]);
    body(&engine, &original, (" w:right=\"3\"", ""), ("w:right=\"3\"", ""));
}

#[test]
fn a_moved_table_goes_with_all_the_engine_forgets_about_it() {
    let row = "<w:tr w:odd=\"1\"><w:tc><w:p w:odd=\"1\"><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr>";
    let table = format!("<w:tbl w:odd=\"1\"><w:tblPr><w:lost/></w:tblPr>{row}</w:tbl>");
    let more = "<w:p><w:r><w:t>first of all</w:t></w:r></w:p><w:p><w:r><w:t>second to none</w:t></w:r></w:p>";
    let engine = Engine::new(&[" w:odd=\"1\"", "<w:lost/>"]);
    let shown = table.replace(" w:odd=\"1\"", "").replace("<w:lost/>", "");
    let edit = |parts: &mut Parts| {
        swap(parts, MAIN, &shown, "");
        swap(parts, MAIN, "<w:sectPr/>", &format!("{shown}<w:sectPr/>"));
    };
    let saved = engine.save(&word(&format!("{table}{more}")), edit);
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    assert!(text.contains(&format!("{more}{table}<w:sectPr/>")), "{text}");
}

#[test]
fn a_table_put_into_a_cell_keeps_its_inner_rows() {
    let row = "<w:tr w:odd=\"1\"><w:tc><w:p w:odd=\"1\"><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr>";
    let table = format!("<w:tbl><w:tblPr/>{row}</w:tbl>");
    let plain = row.replace(" w:odd=\"1\"", "");
    let outer = |inside: &str| format!("<w:tbl><w:tblPr/><w:tr><w:tc>{inside}<w:p/></w:tc></w:tr></w:tbl>");
    let engine = Engine::new(&[" w:odd=\"1\""]);
    let shown = format!("<w:tbl><w:tblPr/>{plain}</w:tbl>");
    let edit = |parts: &mut Parts| swap(parts, MAIN, &shown, &outer(&shown));
    let saved = engine.save(&word(&format!("{table}{PLAIN}")), edit);
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    assert_eq!(saved.how, How::Woven);
    assert!(text.contains(&table), "{text}");
}

#[test]
fn numbers_written_another_way_still_count_as_the_same() {
    let old = "<w:tbl><w:tblPr><w:a w:v=\"1\" w:s=\"2.50\" w:c=\"FfFf00\"/><w:lost/></w:tblPr><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>";
    let told = old
        .replace("w:v=\"1\"", "w:v=\"true\"")
        .replace("2.50", "2.5")
        .replace("FfFf00", "FFFF00")
        .replace("<w:lost/>", "");
    let more = "<w:p><w:r><w:t>first of all</w:t></w:r></w:p>";
    let engine = Engine::default().turning(old, &told);
    let edit = |parts: &mut Parts| {
        swap(parts, MAIN, &told, "");
        swap(parts, MAIN, "<w:sectPr/>", &format!("{told}<w:sectPr/>"));
    };
    let saved = engine.save(&word(&format!("{old}{more}")), edit);
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    assert!(text.contains(&format!("{more}{old}<w:sectPr/>")), "{text}");
}

#[test]
fn a_new_element_with_its_own_prefixes_declares_each_once() {
    let new = format!("<mc:AlternateContent xmlns:mc=\"{MC}\"><mc:Choice xmlns:w14=\"{W14}\" Requires=\"w14\"><w14:x/></mc:Choice></mc:AlternateContent>");
    let other = format!("<y:z xmlns:y=\"why\" xmlns=\"{W14}\"><x/></y:z>");
    let edit = |parts: &mut Parts| swap(parts, MAIN, "<w:sectPr/>", &format!("{new}{other}<w:sectPr/>"));
    weaves(&Engine::default(), &word(PLAIN), edit, edit);
}

#[test]
fn an_old_picture_of_a_box_goes_only_if_the_engine_writes_none() {
    let odd = either(&boxed("in", " w:odd=\"1\""));
    let without = |text: &str| text.replace("<mc:Fallback><w:pict/></mc:Fallback>", "");
    let line = |inside: &str| format!("<w:p><w:r>{inside}</w:r></w:p>");
    let forgetful = Engine::new(&[" w:odd=\"1\""]);
    let edit = |parts: &mut Parts| swap(parts, MAIN, ">in<", ">out<");
    weaves(&forgetful, &word(&line(&odd)), edit, edit);
    let bare = forgetful.turning("<mc:Fallback><w:pict/></mc:Fallback>", "");
    let saved = bare.save(&word(&line(&odd)), edit);
    let wanted = line(&without(&odd).replace(">in<", ">out<"));
    assert_eq!(text_of(&unzip(&saved.bytes), MAIN), document(&wanted));
}

#[test]
fn a_changed_text_says_that_its_spaces_count_only_if_it_must() {
    const OTHER: &str = "word/other.xml";
    let links = rels(&[("rId1", "x", "other.xml")]);
    let holding = |text: &str| {
        let mut parts = word(PLAIN);
        put(&mut parts, "word/_rels/document.xml.rels", &links);
        put(
            &mut parts,
            OTHER,
            &format!("<a w=\"1\"><t>{text}</t><u>x</u></a>"),
        );
        parts
    };
    let always = Engine::default().turning("<t>", "<t xml:space=\"preserve\">");
    let never = Engine::new(&[" w=\"1\""]);
    let marked = |parts: &mut Parts| swap(parts, OTHER, "<t>b", "<t xml:space=\"preserve\"> b");
    let typed = |parts: &mut Parts| swap(parts, OTHER, ">a<", ">b<");
    weaves(&always, &holding("a"), typed, typed);
    let spaced = |parts: &mut Parts| swap(parts, OTHER, ">a<", "> b<");
    weaves(&always, &holding("a"), spaced, |parts| {
        typed(parts);
        marked(parts);
    });
    let both = |parts: &mut Parts| {
        typed(parts);
        marked(parts);
    };
    weaves(&never, &holding("a"), both, both);
}

#[test]
fn words_put_into_an_empty_box_open_it() {
    let drawn = |inside: &str| {
        format!("<w:p><w:r><w:drawing><w:box w:cx=\"5\" w:odd=\"1\"/>{inside}</w:drawing></w:r></w:p>")
    };
    let full = format!("<w:txbxContent>{PLAIN}</w:txbxContent>");
    let engine = Engine::new(&[" w:odd=\"1\""]);
    let original = word(&drawn("<w:txbxContent/>"));
    let edit = |parts: &mut Parts| swap(parts, MAIN, "<w:txbxContent/>", &full);
    weaves(&engine, &original, edit, edit);
}
