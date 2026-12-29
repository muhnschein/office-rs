// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::common::*;
use crate::slides::{engine, shape, slide, three};
use keep::{How, Kind};

const MAIN: &str = "word/document.xml";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const FIRST: &str = "<w:p><w:r><w:t>first</w:t></w:r></w:p>";
const BOLD: &str = "<w:rPr><w:b/></w:rPr>";

fn known(name: &str, text: &str) -> String {
    format!("<w:drawing><inline><docPr id=\"1\" name=\"{name}\"/><w:pic><cNvPr id=\"0\"/></w:pic><w:t>{text}</w:t></inline></w:drawing>")
}

fn both(choice: &str) -> String {
    format!(
        "<mc:AlternateContent xmlns:mc=\"{MC}\"><mc:Choice Requires=\"w\">{choice}</mc:Choice>\
         <mc:Fallback><w:pict/></mc:Fallback></mc:AlternateContent>"
    )
}

fn held(look: &str, drawing: &str) -> String {
    format!("<w:p><w:r>{look}{drawing}</w:r></w:p>")
}

fn moved(ours: &str, theirs: &str, new: &str) -> (keep::Saved, String) {
    let original = word(&format!("{FIRST}{}", held("", ours)));
    let engine = Engine::default().turning(ours, theirs);
    let edit = |parts: &mut Parts| {
        let after = format!("{}{FIRST}", held(BOLD, new));
        swap(parts, MAIN, &format!("{FIRST}{}", held("", theirs)), &after);
    };
    let saved = engine.save(&original, edit);
    let main = text_of(&unzip(&saved.bytes), MAIN).to_string();
    (saved, main)
}

#[test]
fn a_drawing_moved_with_a_changed_paragraph_stays_the_original() {
    let theirs = known("Shape", "a");
    let placed = |at: &str| theirs.replace("<docPr", &format!("{at}<docPr"));
    for (ours, theirs) in [
        (both(&theirs), theirs.clone()),
        ("<w:pict><w:t>a</w:t></w:pict>".to_string(), theirs.clone()),
        (
            both(&placed(
                "<pctPosHOffset>7</pctPosHOffset><pctPosVOffset>8</pctPosVOffset>",
            )),
            placed("<posOffset>1</posOffset><posOffset>2</posOffset>"),
        ),
    ] {
        let (saved, main) = moved(&ours, &theirs, &theirs);
        let wanted = document(&format!("{}{FIRST}", held(BOLD, &ours)));
        assert_eq!(main, wanted);
        assert_eq!((saved.how, lost(&saved)), (How::Woven, vec![]));
    }
}

#[test]
fn a_drawing_in_a_control_in_a_moved_paragraph_stays_the_original() {
    let theirs = known("Shape", "a");
    let held = |look: &str, drawing: &str| {
        format!(
            "<w:p><w:sdt><w:sdtContent><w:hyperlink><w:r>{look}{drawing}</w:r></w:hyperlink></w:sdtContent></w:sdt></w:p>"
        )
    };
    let ours = both(&theirs);
    let original = word(&format!("{FIRST}{}", held("", &ours)));
    let before = format!("{FIRST}{}", held("", &theirs));
    let edit = |parts: &mut Parts| {
        swap(parts, MAIN, &before, &format!("{}{FIRST}", held(BOLD, &theirs)));
    };
    weaves(
        &Engine::default().turning(&ours, &theirs),
        &original,
        edit,
        |parts| {
            put(parts, MAIN, &document(&format!("{}{FIRST}", held(BOLD, &ours))));
        },
    );
}

#[test]
fn a_drawing_that_moves_and_changes_is_reported_when_its_original_goes() {
    let theirs = known("Shape", "a");
    let (saved, main) = moved(&both(&theirs), &theirs, &known("Shape", "b"));
    assert!(!main.contains("Fallback"), "{main}");
    assert_eq!(
        (saved.how, lost(&saved)),
        (How::Woven, vec![(Kind::Formatting, 1)])
    );
}

#[test]
fn a_shape_that_changes_and_moves_to_the_front_is_reported() {
    let slide_part = "ppt/slides/slide1.xml";
    let odd = " odd=\"1\"";
    let extra = |shape: String| shape.replace("<p:spPr", &format!("<p:spPr{odd}"));
    let (one, two) = (shape(2, "One", "a"), shape(3, "Two", "first"));
    let mut original = three();
    put(
        &mut original,
        slide_part,
        &slide(&format!("{}{two}", extra(one.clone()))),
    );
    for (new, reported) in [
        (one.replace(">a<", ">b<"), vec![(Kind::Formatting, 1)]),
        (one.clone(), vec![]),
    ] {
        let engine = engine().turning(odd, "");
        let edit = |parts: &mut Parts| {
            swap(parts, slide_part, &format!("{one}{two}"), &format!("{two}{new}"));
        };
        let saved = engine.save(&original, edit);
        assert_eq!((saved.how, lost(&saved)), (How::Woven, reported));
    }
}

#[test]
fn a_new_drawing_is_no_loss() {
    let theirs = known("Shape", "a");
    let again = theirs
        .replace("name=\"Shape\"", "name=\"Shape2\"")
        .replace("id=\"1\"", "id=\"2\"");
    for new in [
        format!("{theirs}{}", known("Other", "b")),
        format!("{}{again}", known("Shape", "b")),
    ] {
        let (saved, main) = moved(&both(&theirs), &theirs, &new);
        assert!(main.contains("Fallback"), "{main}");
        assert_eq!((saved.how, lost(&saved)), (How::Woven, vec![]));
    }
}
