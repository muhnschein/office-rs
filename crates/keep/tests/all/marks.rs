// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use keep::How;

const MAIN: &str = "word/document.xml";
const W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";
const START: &str = "<w:commentRangeStart w:id=\"0\"/>";
const END: &str = "<w:commentRangeEnd w:id=\"0\"/>";
const REFERENCE: &str = "<w:r><w:commentReference w:id=\"0\"/></w:r>";

fn run(look: &str, text: &str) -> String {
    let look = if look.is_empty() {
        String::new()
    } else {
        format!("<w:rPr>{look}</w:rPr>")
    };
    format!("<w:r>{look}<w:t xml:space=\"preserve\">{text}</w:t></w:r>")
}

fn para(inside: &str) -> String {
    format!("<w:p>{inside}</w:p>")
}

fn line(text: &str) -> String {
    para(&run("", text))
}

fn both_ends(parts: &mut Parts) {
    swap(parts, MAIN, "one ", "One ");
    swap(parts, MAIN, "three", "threE");
}

#[test]
fn two_edits_in_a_paragraph_leave_what_lies_between_alone() {
    let glow = "<w:effect w:val=\"shimmer\"/>";
    let empty = "<w:rPr></w:rPr>";
    let (one, two, three) = (run("", "one "), run(glow, "two "), run("", "three"));
    let original = word(&para(&format!("{one}{two}{three}")));
    weaves(&Engine::new(&[glow, empty]), &original, both_ends, both_ends);
    let marked = word(&para(&format!(
        "{one}{START}{}{END}{REFERENCE}{three}",
        run("", "two ")
    )));
    let engine = Engine::new(&[START, END, REFERENCE]);
    weaves(&engine, &marked, both_ends, both_ends);
}

#[test]
fn an_empty_run_is_no_twin_of_a_comment_mark() {
    let empty = "<w:r><w:rPr><w:i/></w:rPr></w:r>";
    let text = run("", "text");
    let split = |parts: &mut Parts| {
        let new = format!("</w:p><w:p>{}{END}{REFERENCE}", run("", "Zq"));
        swap(parts, MAIN, &format!("{END}{REFERENCE}"), &new);
    };
    for after in [empty, ""] {
        let original = word(&para(&format!("{START}{text}{empty}{END}{REFERENCE}{after}")));
        let saved = Engine::new(&[empty]).save(&original, split);
        let got = unzip(&saved.bytes);
        assert_eq!(text_of(&got, MAIN).matches("commentReference").count(), 1);
    }
}

fn table(rows: &[&str]) -> String {
    let rows = rows
        .iter()
        .map(|cell| format!("<w:tr><w:tc>{cell}</w:tc></w:tr>"))
        .collect::<Vec<_>>()
        .concat();
    format!("<w:tbl>{rows}</w:tbl>")
}

fn copied_row(engine: &Engine, cell: &str) -> String {
    let original = word(&table(&[&line("head"), cell]));
    let saved = engine.save(&original, |parts| {
        let new = format!("<w:tr><w:tc>{}</w:tc></w:tr></w:tbl>", line("yes"));
        swap(parts, MAIN, "</w:tbl>", &new);
    });
    assert_eq!(saved.how, How::Woven);
    text_of(&unzip(&saved.bytes), MAIN).to_owned()
}

#[test]
fn a_copied_row_brings_no_second_control_of_the_same_number() {
    let (open, close) = (
        "<w:sdt><w:sdtPr><w:id w:val=\"77\"/><w:text/></w:sdtPr><w:sdtContent>",
        "</w:sdtContent></w:sdt>",
    );
    let cell = format!("{open}{}{close}", line("yes"));
    let engine = Engine::new(&[close]).cutting("<w:sdt>", "<w:sdtContent>");
    let got = copied_row(&engine, &cell);
    assert_eq!(got.matches("w:val=\"77\"").count(), 1, "{got}");
    assert_eq!(got.matches("<w:text/>").count(), 2, "{got}");
}

#[test]
fn a_copied_row_brings_no_second_mark_of_the_same_comment() {
    let tail = format!("{END}{REFERENCE}");
    let cell = para(&format!("{START}{}{tail}", run("", "yes")));
    let got = copied_row(&Engine::new(&[START, &tail]), &cell);
    assert_eq!(got.matches("commentReference").count(), 1, "{got}");
    assert_eq!(got.matches("commentRangeStart").count(), 1, "{got}");
}

const HERE: &str = "<w:bookmarkStart w:id=\"5\" w:name=\"here\"/><w:bookmarkEnd w:id=\"5\"/>";

fn mover() -> Engine {
    let from = format!("</w:p>{HERE}<w:p>");
    Engine::default().turning(&from, &format!("{HERE}</w:p><w:p>"))
}

#[test]
fn a_bookmark_the_engine_moves_is_not_there_twice() {
    let original = word(&format!("{}{HERE}{}", line("one"), line("two")));
    let halves = "o</w:t></w:r></w:p><w:p><w:r><w:t xml:space=\"preserve\">ne</w:t></w:r>";
    for (from, to) in [("one", "onex"), ("one</w:t></w:r>", halves)] {
        let saved = mover().save(&original, |parts| swap(parts, MAIN, from, to));
        let got = unzip(&saved.bytes);
        assert_eq!(text_of(&got, MAIN).matches(HERE).count(), 1);
        assert_eq!(text_of(&got, MAIN).matches("bookmarkEnd").count(), 1);
    }
}

#[test]
fn bookmarks_that_were_there_twice_stay_both() {
    let original = word(&format!("{}{HERE}{HERE}", line("one")));
    let edit = |parts: &mut Parts| swap(parts, MAIN, "one", "onex");
    let saved = Engine::default().save(&original, edit);
    let got = unzip(&saved.bytes);
    assert_eq!(text_of(&got, MAIN).matches(HERE).count(), 2);
}

fn numbered(id: &str, text: &str) -> String {
    let marks = format!("<w:p xmlns:n=\"{W14}\" n:paraId=\"{id}\" n:textId=\"9\">");
    line(text).replace("<w:p>", &marks)
}

#[test]
fn a_paragraph_that_moved_leaves_no_twin_of_its_number() {
    let same = |id: &str| numbered(id, "same");
    let original = word(&[same("1"), numbered("2", "two"), same("3"), numbered("4", "four")].concat());
    let engine = Engine::default().cutting(" n:paraId=\"", "\"");
    let saved = engine.save(&original, |parts| {
        let plain = |text: &str| {
            let own = numbered("", text);
            own.replace(" n:paraId=\"\"", "")
        };
        let new = [
            plain("two"),
            plain("four"),
            plain("same"),
            plain("same"),
            plain("same"),
        ]
        .concat();
        put(parts, MAIN, &document(&new));
    });
    let got = unzip(&saved.bytes);
    for id in ["1", "2", "3", "4"] {
        let mark = format!("paraId=\"{id}\"");
        assert!(text_of(&got, MAIN).matches(&mark).count() <= 1, "{id}");
    }
}

fn reference(id: u32) -> String {
    REFERENCE.replace("\"0\"", &format!("\"{id}\""))
}

#[test]
fn a_comment_mark_the_engine_moves_past_another_keeps_its_number() {
    let end = |id: u32| END.replace("\"0\"", &format!("\"{id}\""));
    let ours = [end(0), end(1), end(2), reference(2), reference(0), reference(1)].concat();
    let theirs = [end(0), reference(0), end(1), reference(1), end(2), reference(2)].concat();
    let original = word(&para(&format!("{}{ours}", run("", "ab cd"))));
    let engine = Engine::default().turning(&ours, &theirs);
    let before = format!("{}{theirs}", run("", "ab cd"));
    let less = theirs.replace(&reference(1), "");
    for (after, how) in [
        (format!("{}</w:p><w:p>{theirs}", run("", "ab")), How::Woven),
        (format!("{}</w:p><w:p>{less}", run("", "ab cd")), How::Woven),
        (format!("{theirs}{}", run("", "ab cd")), How::Woven),
        (format!("{}{less}", run("", "ab cd")), How::Coarse),
    ] {
        let saved = engine.save(&original, |parts| swap(parts, MAIN, &before, &after));
        let got = unzip(&saved.bytes);
        for id in [0, 1, 2] {
            let mark = format!("commentReference w:id=\"{id}\"");
            let count = |text: &str| text.matches(&mark).count();
            assert_eq!(count(text_of(&got, MAIN)), count(&after), "{id} {after}");
        }
        assert_eq!((saved.how, lost(&saved)), (how, vec![]), "{after}");
    }
}
