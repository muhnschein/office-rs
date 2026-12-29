// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use crate::slides::{self, deck};
use keep::How;

const MAIN: &str = "word/document.xml";
const ODD: &str = "<w:odd w:val=\"1\"/>";

fn text(text: &str) -> String {
    format!("<w:t xml:space=\"preserve\">{text}</w:t>")
}

fn run(look: &str, inside: &str) -> String {
    format!("<w:r>{look}{inside}</w:r>")
}

fn para(inside: &str) -> String {
    format!("<w:p>{inside}</w:p>")
}

fn becomes(engine: &Engine, old: &str, edit: impl Fn(&mut Parts), new: &str) {
    weaves(engine, &word(old), edit, |parts| put(parts, MAIN, &document(new)));
}

#[test]
fn a_letter_typed_beside_a_tab_leaves_the_tab() {
    let start = format!("{}<w:tab/>", text("ab"));
    let edit = |parts: &mut Parts| swap(parts, MAIN, "cd<", "Xd<");
    let old = para(&run("", &format!("{start}{}", text("cd"))));
    let new = para(&[run("", &start), run("", &text("Xd"))].concat());
    becomes(&Engine::new(&[ODD]), &old, edit, &new);
}

#[test]
fn typed_words_take_a_look_the_engine_forgets() {
    let odd = format!("<w:rPr>{ODD}</w:rPr>");
    let bold = "<w:rPr><w:b/></w:rPr>";
    let engine = Engine::new(&[&odd]);
    let old = para(&[run(bold, &text("ab")), run(&odd, &text("cd"))].concat());
    let typed = |parts: &mut Parts| {
        let new = run("", &text("x"));
        swap(parts, MAIN, "<w:p>", &format!("<w:p>{new}"));
    };
    let new = [
        run(&odd, &text("x")),
        run(bold, &text("ab")),
        run(&odd, &text("cd")),
    ];
    becomes(&engine, &old, typed, &para(&new.concat()));
}

#[test]
fn typed_words_take_the_nearest_run_that_looks_the_same() {
    let look = |odd: &str| format!("<w:rPr><w:b/>{odd}</w:rPr>");
    let (odd, more) = (look(ODD), look("<w:odd w:val=\"2\"/>"));
    let engine = Engine::new(&[ODD, "<w:odd w:val=\"2\"/>"]);
    let line = |x: &str| {
        let mark = run("", "<w:tab/>");
        para(
            &[
                run(&odd, &text("ab")),
                mark.clone(),
                x.to_string(),
                mark,
                run(&more, &text("c")),
            ]
            .concat(),
        )
    };
    let typed = |parts: &mut Parts| {
        let tab = run("", "<w:tab/>");
        let new = run(&look(""), &text("x"));
        swap(parts, MAIN, &format!("{tab}{tab}"), &format!("{tab}{new}{tab}"));
    };
    becomes(&engine, &line(""), typed, &line(&run(&more, &text("x"))));
}

#[test]
fn runs_between_two_changes_keep_their_very_bytes() {
    let look = |size: u32| format!("<w:rPr><w:sz w:val=\"{size}\"/></w:rPr>");
    let middle = run(&look(2), "<w:t>, bb, </w:t>");
    let line =
        |a: &str, c: &str| para(&[run(&look(1), &text(a)), middle.clone(), run(&look(3), &text(c))].concat());
    let edit = |parts: &mut Parts| {
        swap(parts, MAIN, ">aa<", ">xa<");
        swap(parts, MAIN, ">cc<", ">cy<");
    };
    becomes(&Engine::default(), &line("aa", "cc"), edit, &line("xa", "cy"));
}

#[test]
fn what_the_engine_never_showed_stays_in_a_cut_out_piece() {
    let odd = "<w:thing w:val=\"1\"/>";
    let line = |a: &str, c: &str| para(&[run("", &text(a)), odd.to_string(), run("", &text(c))].concat());
    let cut = |parts: &mut Parts| {
        let both = [run("", &text("ab")), run("", &text("cd"))].concat();
        let left = [run("", &text("a")), run("", &text("d"))].concat();
        swap(parts, MAIN, &both, &left);
    };
    becomes(&Engine::new(&[odd]), &line("ab", "cd"), cut, &line("a", "d"));
}

#[test]
fn a_paragraph_the_engine_reads_otherwise_is_replaced_alone() {
    let symbol = "<w:sym w:char=\"F0\"/>";
    let engine = Engine::new(&[ODD]).turning(symbol, "<w:t>z</w:t>");
    let line = |more: &str, inside: &str| para(&run(&format!("<w:rPr><w:b/>{more}</w:rPr>"), inside));
    let old = [line(ODD, symbol), line(ODD, &text("ab"))].concat();
    let edit = |parts: &mut Parts| {
        swap(parts, MAIN, ">z<", ">y<");
        swap(parts, MAIN, ">ab<", ">xb<");
    };
    let saved = engine.save(&word(&old), edit);
    let new = [line(ODD, "<w:t>y</w:t>"), line(ODD, &text("xb"))].concat();
    assert_eq!(text_of(&unzip(&saved.bytes), MAIN), document(&new));
    assert_eq!(saved.how, How::Woven);
}

#[test]
fn typing_into_a_tagged_word_keeps_a_tag_the_engine_knows() {
    let tagged = |inside: &str| {
        let words = run("", &text(inside));
        let words = format!("<w:smartTag w:element=\"city\">{words}</w:smartTag>");
        para(&[run("", &text("in ")), words, run("", &text(" now"))].concat())
    };
    let edit = |parts: &mut Parts| swap(parts, MAIN, ">Oslo<", ">Osla<");
    becomes(&Engine::default(), &tagged("Oslo"), edit, &tagged("Osla"));
    let engine = Engine::new(&["<w:smartTag w:element=\"city\">", "</w:smartTag>"]);
    let near = |parts: &mut Parts| swap(parts, MAIN, ">in <", ">On <");
    becomes(
        &engine,
        &tagged("Oslo"),
        near,
        &tagged("Oslo").replace("in ", "On "),
    );
    let plain = [run("", &text("in ")), run("", &text("Osla now"))].concat();
    becomes(&engine, &tagged("Oslo"), edit, &para(&plain));
}

#[test]
fn paragraph_settings_that_go_are_gone() {
    let own = format!("<w:pPr><w:jc w:val=\"end\"/>{ODD}</w:pPr>");
    let line = |settings: &str| para(&format!("{settings}{}", run("", &text("ab"))));
    let edit = |parts: &mut Parts| swap(parts, MAIN, "<w:pPr><w:jc w:val=\"end\"/></w:pPr>", "");
    becomes(&Engine::new(&[ODD]), &line(&own), edit, &line(""));
}

#[test]
fn words_typed_into_an_empty_line_of_a_slide_go_before_its_end_mark() {
    const SLIDE: &str = "ppt/slides/slide1.xml";
    let end = "<a:endParaRPr lang=\"en\"/>";
    let slide = |line: &str| {
        let whole = slides::slide(&slides::shape(2, "Box", "x"));
        whole.replace("<a:r><a:t>x</a:t></a:r>", line)
    };
    let links = rels(&[("rId1", "slide", "slides/slide1.xml")]);
    let parts = [
        (slides::MAIN, &*deck(&[("256", "rId1")])),
        (slides::LINKS, &links),
        (SLIDE, &slide(end)),
    ];
    let typed = format!("<a:r><a:t>hi</a:t></a:r>{end}");
    let edit = |parts: &mut Parts| swap(parts, SLIDE, end, &typed);
    let engine = Engine::new(&[slides::FORGOTTEN]);
    weaves(&engine, &with_main(slides::MAIN, &parts), edit, edit);
}
