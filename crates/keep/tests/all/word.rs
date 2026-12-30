// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use keep::How;

const MAIN: &str = "word/document.xml";
const THEMED: &str = "<w:color w:val=\"4F81BD\" w:themeColor=\"accent1\"/>";

fn para(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn themed() -> Engine {
    Engine::new(&[" w:themeColor=\"accent1\""])
}

#[test]
fn typing_changes_only_the_typed_letters() {
    let original = format!(
        "<w:p w:rsidR=\"00A1\"><w:pPr><w:jc w:val=\"both\"/></w:pPr><w:r w:rsidRPr=\"00B2\"><w:rPr>{THEMED}</w:rPr>\
         <w:t>One line</w:t></w:r></w:p>{}",
        para("Two")
    );
    let engine = themed()
        .turning(" w:rsidR=\"00A1\"", "")
        .turning(" w:rsidRPr=\"00B2\"", "");
    let wish = "<w:t xml:space=\"preserve\">One new line</w:t>";
    body(
        &engine,
        &original,
        ("One line", "One new line"),
        ("<w:t>One line</w:t>", wish),
    );
}

#[test]
fn typing_after_the_last_letter_stays_in_the_run() {
    let original = para("Hello");
    let wish = "<w:t xml:space=\"preserve\">Hello!</w:t>";
    body(
        &Engine::default(),
        &original,
        ("Hello", "Hello!"),
        ("<w:t>Hello</w:t>", wish),
    );
}

#[test]
fn a_new_paragraph_goes_between_its_neighbours() {
    let original = format!(
        "{}<w:p><w:r><w:rPr>{THEMED}</w:rPr><w:t>b</w:t></w:r></w:p>",
        para("a")
    );
    let edit = (
        "<w:t>a</w:t></w:r></w:p>",
        "<w:t>a</w:t></w:r></w:p><w:p><w:r><w:t>new</w:t></w:r></w:p>",
    );
    body(&themed(), &original, edit, edit);
}

#[test]
fn a_deleted_paragraph_takes_nothing_else_along() {
    let original = format!(
        "{}{}<w:p><w:r><w:rPr>{THEMED}</w:rPr><w:t>c</w:t></w:r></w:p>",
        para("a"),
        para("b")
    );
    let gone = para("b");
    body(&themed(), &original, (&gone, ""), (&gone, ""));
}

#[test]
fn a_split_paragraph_keeps_the_look_of_both_halves() {
    let run = |text: &str| format!("<w:r><w:rPr>{THEMED}</w:rPr><w:t>{text}</w:t></w:r>");
    let original = format!("<w:p>{}</w:p>", run("onetwo"));
    let plain = "<w:r><w:rPr><w:color w:val=\"4F81BD\"/></w:rPr><w:t>";
    let edit = (
        format!("<w:p>{plain}onetwo</w:t></w:r></w:p>"),
        format!("<w:p>{plain}one</w:t></w:r></w:p><w:p>{plain}two</w:t></w:r></w:p>"),
    );
    let saved = themed().save(&word(&original), |parts| swap(parts, MAIN, &edit.0, &edit.1));
    assert_eq!(saved.how, How::Woven);
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    assert!(text.contains("one</w:t></w:r></w:p><w:p>"), "{text}");
    assert!(
        text.contains(&format!("{THEMED}</w:rPr><w:t xml:space=\"preserve\">one<")),
        "{text}"
    );
}

#[test]
fn a_bold_word_leaves_the_letters_around_it_alone() {
    let original = "<w:p><w:r w:rsidR=\"1\"><w:t>one two three</w:t></w:r></w:p>";
    let engine = Engine::new(&[" w:rsidR=\"1\""]);
    let edit = (
        "<w:r><w:t>one two three</w:t></w:r>",
        "<w:r><w:t xml:space=\"preserve\">one </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>two</w:t></w:r>\
         <w:r><w:t xml:space=\"preserve\"> three</w:t></w:r>",
    );
    let wish = "<w:r w:rsidR=\"1\"><w:t xml:space=\"preserve\">one </w:t></w:r><w:r><w:rPr><w:b/></w:rPr>\
                <w:t xml:space=\"preserve\">two</w:t></w:r><w:r w:rsidR=\"1\"><w:t xml:space=\"preserve\"> three</w:t></w:r>";
    body(
        &engine,
        original,
        edit,
        ("<w:r w:rsidR=\"1\"><w:t>one two three</w:t></w:r>", wish),
    );
}

#[test]
fn a_new_colour_drops_the_theme_colour_that_would_hide_it() {
    let original = format!("<w:p><w:pPr><w:rPr>{THEMED}</w:rPr></w:pPr></w:p>");
    let edit = ("w:val=\"4F81BD\"", "w:val=\"FF0000\"");
    body(
        &themed(),
        &original,
        edit,
        (THEMED, "<w:color w:val=\"FF0000\" />"),
    );
}

#[test]
fn text_inside_a_dropped_smart_tag_is_edited_once() {
    let original = "<w:p><w:r><w:t>Park, </w:t></w:r><w:smartTag w:element=\"State\"><w:r><w:t>CA</w:t></w:r></w:smartTag>\
                    <w:r><w:t>, 91304</w:t></w:r></w:p>";
    let engine = Engine::new(&["<w:smartTag w:element=\"State\">", "</w:smartTag>"]);
    let edit = ("91304", "91305");
    let wish = ("<w:t>, 91304</w:t>", "<w:t xml:space=\"preserve\">, 91305</w:t>");
    body(&engine, original, edit, wish);
}

#[test]
fn an_edit_across_a_dropped_smart_tag_loses_no_letter() {
    let original = "<w:p><w:r><w:t>in </w:t></w:r><w:smartTag w:element=\"State\"><w:r><w:t>CA</w:t></w:r><w:r><w:t>X</w:t></w:r>\
                    </w:smartTag><w:r><w:t> now</w:t></w:r></w:p>";
    let engine = Engine::new(&["<w:smartTag w:element=\"State\">", "</w:smartTag>"]);
    let saved = engine.save(&word(original), |parts| swap(parts, MAIN, "CA", "NY"));
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    let letters: String = text
        .split("<w:t")
        .skip(1)
        .filter_map(|t| t.split(['>', '<']).nth(1))
        .collect();
    assert_eq!(letters, "in NYX now");
}

#[test]
fn marks_the_engine_forgets_stay_where_they_were() {
    let original =
        "<w:p><w:proofErr w:type=\"spellStart\"/><w:r><w:t>wrod</w:t></w:r><w:proofErr w:type=\"spellEnd\"/>\
                    <w:r><w:t xml:space=\"preserve\"> end</w:t></w:r></w:p>";
    let engine = Engine::new(&[
        "<w:proofErr w:type=\"spellStart\"/>",
        "<w:proofErr w:type=\"spellEnd\"/>",
    ]);
    let wish = (
        "<w:t xml:space=\"preserve\"> end</w:t>",
        "<w:t xml:space=\"preserve\"> end.</w:t>",
    );
    body(&engine, original, (" end", " end."), wish);
}

#[test]
fn renumbered_bookmarks_keep_their_own_numbers() {
    let original = format!(
        "<w:p><w:bookmarkStart w:id=\"40\" w:name=\"here\"/><w:r><w:t>a</w:t></w:r><w:bookmarkEnd w:id=\"40\"/></w:p>{}",
        para("b")
    );
    let engine = Engine::default().turning("w:id=\"40\"", "w:id=\"1\"");
    body(
        &engine,
        &original,
        ("<w:t>b</w:t>", "<w:t>c</w:t>"),
        ("<w:t>b</w:t>", "<w:t xml:space=\"preserve\">c</w:t>"),
    );
}

#[test]
fn a_new_bookmark_gets_one_free_number_for_both_ends() {
    let original = format!(
        "<w:p><w:bookmarkStart w:id=\"2\" w:name=\"here\"/><w:r><w:t>a</w:t></w:r><w:bookmarkEnd w:id=\"2\"/></w:p>{}",
        para("b")
    );
    let engine = Engine::default().turning("w:id=\"2\"", "w:id=\"1\"");
    let edit = |parts: &mut Parts| {
        let new = "<w:p><w:bookmarkStart w:id=\"2\" w:name=\"new\"/><w:r><w:t>b</w:t></w:r><w:bookmarkEnd w:id=\"2\"/></w:p>";
        swap(parts, MAIN, &para("b"), new);
    };
    let saved = Engine::default()
        .turning("w:id=\"2\" w:name=\"here\"", "w:id=\"1\" w:name=\"here\"")
        .save(&word(&original), edit);
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    assert!(
        text.contains("<w:bookmarkStart w:id=\"3\" w:name=\"new\"/>"),
        "{text}"
    );
    assert!(text.contains("<w:bookmarkEnd w:id=\"3\"/>"), "{text}");
    assert!(engine.save(&word(&original), |_| {}).how == How::Untouched);
}

#[test]
fn a_new_bookmark_in_a_file_without_any_keeps_both_ends_together() {
    let new = "<w:p><w:bookmarkStart w:id=\"1\" w:name=\"new\"/><w:r><w:t>b</w:t></w:r><w:bookmarkEnd w:id=\"1\"/></w:p>";
    let wish = new.replace("<w:t>", "<w:t xml:space=\"preserve\">");
    body(
        &Engine::default(),
        &para("b"),
        (&para("b"), new),
        (&para("b"), &wish),
    );
}

#[test]
fn a_field_split_over_runs_survives_an_edit_beside_it() {
    let field = |text: &str| format!("<w:r><w:instrText>{text}</w:instrText></w:r>");
    let kind = |k: &str| format!("<w:r><w:fldChar w:fldCharType=\"{k}\"/></w:r>");
    let original = format!(
        "<w:p>{}{}{}{}<w:r><w:t>3</w:t></w:r>{}<w:r><w:t xml:space=\"preserve\"> pages</w:t></w:r></w:p>",
        kind("begin"),
        field("PA"),
        field("GE"),
        kind("separate"),
        kind("end")
    );
    let engine = Engine::default().turning(&format!("{}{}", field("PA"), field("GE")), &field("PAGE"));
    body(&engine, &original, (" pages", " sheets"), (" pages", " sheets"));
}

#[test]
fn a_simple_field_the_engine_rewrites_survives_an_edit_before_it() {
    let simple = "<w:fldSimple w:instr=\" SEQ f \"><w:r><w:t>1</w:t></w:r></w:fldSimple>";
    let long = "<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText> SEQ f </w:instrText></w:r>\
                <w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>";
    let original = format!("<w:p><w:r><w:t xml:space=\"preserve\">picture </w:t></w:r>{simple}</w:p>");
    let engine = Engine::default().turning(simple, long);
    body(
        &engine,
        &original,
        ("picture ", "picture no "),
        ("picture ", "picture no "),
    );
}

#[test]
fn an_old_drawing_survives_a_change_to_the_look_of_its_run() {
    let old = "<w:pict><v:rect xmlns:v=\"urn:schemas-microsoft-com:vml\" fillcolor=\"red\"/></w:pict>";
    let new = "<w:drawing><w:x/></w:drawing>";
    let original = format!("<w:p><w:r><w:t>a</w:t>{old}</w:r></w:p>");
    let engine = Engine::default().turning(old, new);
    let edit = ("<w:r><w:t>a</w:t>", "<w:r><w:rPr><w:b/></w:rPr><w:t>a</w:t>");
    let wish = (
        "<w:r><w:t>a</w:t>",
        "<w:r><w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">a</w:t>",
    );
    body(&engine, &original, edit, wish);
}

#[test]
fn a_changed_column_width_replaces_the_whole_grid() {
    let grid =
        |a: u32, b: u32| format!("<w:tblGrid><w:gridCol w:w=\"{a}\"/><w:gridCol w:w=\"{b}\"/></w:tblGrid>");
    let cell = |text: &str| {
        format!(
            "<w:tc><w:tcPr><w:tcW w:w=\"5\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
            para(text)
        )
    };
    let table = format!(
        "<w:tbl><w:tblPr/>{}<w:tr>{}{}</w:tr></w:tbl>",
        grid(5, 6),
        cell("a"),
        cell("b")
    );
    body(
        &Engine::default(),
        &table,
        (&grid(5, 6), &grid(7, 6)),
        (&grid(5, 6), &grid(7, 6)),
    );
}

#[test]
fn a_new_table_row_lands_after_the_right_row() {
    let row = |text: &str| {
        format!(
            "<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc>{}</w:tc></w:tr>",
            para(text)
        )
    };
    let original = format!(
        "<w:tbl><w:tblPr><w:tblLook w:val=\"04A0\"/></w:tblPr>{}{}</w:tbl>",
        row("a"),
        row("b")
    );
    let engine = Engine::new(&["<w:tblLook w:val=\"04A0\"/>"]);
    let edit = (row("a"), format!("{}{}", row("a"), row("n")));
    body(&engine, &original, (&edit.0, &edit.1), (&edit.0, &edit.1));
}

#[test]
fn a_property_goes_where_the_schema_wants_it() {
    let original = "<w:p><w:pPr><w:keepNext/><w:kinsoku w:val=\"0\"/><w:jc w:val=\"left\"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>";
    let engine = Engine::new(&["<w:kinsoku w:val=\"0\"/>"]);
    let edit = ("<w:keepNext/>", "<w:keepNext/><w:spacing w:after=\"9\"/>");
    let wish = (
        "<w:kinsoku w:val=\"0\"/>",
        "<w:kinsoku w:val=\"0\"/><w:spacing w:after=\"9\"/>",
    );
    body(&engine, original, edit, wish);
}

#[test]
fn an_unknown_property_gives_way_to_the_new_value_of_the_same_kind() {
    let original = "<w:p><w:pPr><w:jc w:val=\"odd\"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>";
    let engine = Engine::new(&["<w:jc w:val=\"odd\"/>"]);
    body(
        &engine,
        original,
        ("<w:pPr>", "<w:pPr><w:jc w:val=\"right\"/>"),
        ("w:val=\"odd\"", "w:val=\"right\""),
    );
}

#[test]
fn a_comment_mark_between_paragraphs_survives() {
    let mark = "<w:commentRangeEnd w:id=\"3\"/>";
    let original = format!("{}{mark}<w:p><w:pPr/><w:r><w:t>b</w:t></w:r></w:p>", para("a"));
    let engine = Engine::default().turning(&format!("{mark}<w:p><w:pPr/>"), &format!("<w:p><w:pPr/>{mark}"));
    let saved = engine.save(&word(&original), |parts| swap(parts, MAIN, "<w:t>b<", "<w:t>bc<"));
    assert_eq!(saved.how, How::Woven);
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    assert!(
        text.contains(&format!(
            "<w:p><w:pPr/>{mark}<w:r><w:t xml:space=\"preserve\">bc</w:t></w:r></w:p>"
        )),
        "{text}"
    );
}

#[test]
fn an_undone_edit_gives_back_the_original() {
    let original = word(&format!(
        "<w:p><w:r><w:rPr>{THEMED}</w:rPr><w:t>c</w:t></w:r></w:p>"
    ));
    let saved = themed().save(&original, |_| {});
    assert_eq!(saved.bytes, zip(&original));
    assert_eq!((saved.how, saved.lost), (How::Untouched, vec![]));
}

#[test]
fn a_new_prefix_is_declared_at_the_root_and_ignorable() {
    let original = para("a");
    let edit = |parts: &mut Parts| {
        let head = "<w:document ";
        let new = "<w:document xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" mc:Ignorable=\"w14\" \
                   xmlns:w14=\"urn:w14\" ";
        swap(parts, MAIN, head, new);
        swap(
            parts,
            MAIN,
            &para("a"),
            &format!(
                "{}<w:p><w:r><w:rPr><w14:glow/></w:rPr><w:t>b</w:t></w:r></w:p>",
                para("a")
            ),
        );
    };
    let saved = Engine::default().save(&word(&original), edit);
    let text = text_of(&unzip(&saved.bytes), MAIN).to_string();
    assert_eq!(saved.how, How::Woven, "{text}");
    let root = &text[..text.find('>').unwrap()];
    for wanted in ["xmlns:w14=\"urn:w14\"", "mc:Ignorable=\"w14\"", "xmlns:mc=\"http"] {
        assert_eq!(root.matches(wanted).count(), 1, "{wanted} in {root}");
    }
}
