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
    let main = text_of(&unzip(&saved.bytes), MAIN).to_owned();
    (saved, main)
}

#[test]
fn a_drawing_moved_with_a_changed_paragraph_stays_the_original() {
    let theirs = known("Shape", "a");
    let placed = |at: &str| theirs.replace("<docPr", &format!("{at}<docPr"));
    for (ours, theirs) in [
        (both(&theirs), theirs.clone()),
        ("<w:pict><w:t>a</w:t></w:pict>".to_owned(), theirs.clone()),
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
fn a_copied_drawing_gets_its_own_number_beside_a_changed_frame() {
    let framed = |id: u32, date: u32, text: &str| {
        format!(
            "<w:p><w:ins w:date=\"{date}\"><w:r><w:drawing><inline><docPr id=\"{id}\"/></inline></w:drawing></w:r></w:ins>\
             <w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>"
        )
    };
    let before = framed(1, 1, "a long line of text");
    let original = word(&before);
    for (one, other) in [(1, 2), (2, 1)] {
        let both = framed(one, 2, "a long line of text") + &framed(other, 1, "a long line");
        let saved = Engine::default().save(&original, |parts| swap(parts, MAIN, &before, &both));
        let got = unzip(&saved.bytes);
        let ids: Vec<&str> = text_of(&got, MAIN)
            .split("docPr id=")
            .skip(1)
            .map(|s| s.split('"').nth(1).unwrap())
            .collect();
        assert_eq!((saved.how, ids.len()), (How::Woven, 2));
        assert_ne!(ids[0], ids[1]);
    }
}

#[test]
fn drawings_the_engine_sees_no_difference_between_keep_their_own_originals() {
    let plain = known("Shape", "a");
    let odd = |at: u32| plain.replace("<inline>", &format!("<inline odd=\"{at}\">"));
    let engine = Engine::new(&[" odd=\"1\"", " odd=\"2\""]);
    let original = word(&format!("{FIRST}{}", held("", &(odd(1) + &odd(2)))));
    let before = format!("{FIRST}{}", held("", &format!("{plain}{plain}")));
    let new = known("New", "b");
    for after in [
        format!("{FIRST}{}", held(BOLD, &format!("{new}{plain}{plain}"))),
        format!("{}{FIRST}", held(BOLD, &format!("{plain}{plain}"))),
    ] {
        let saved = engine.save(&original, |parts| swap(parts, MAIN, &before, &after));
        let got = unzip(&saved.bytes);
        let main = text_of(&got, MAIN);
        let odds: Vec<&str> = main
            .split(" odd=")
            .skip(1)
            .map(|s| s.split('"').nth(1).unwrap())
            .collect();
        assert_eq!(odds, ["1", "2"], "{main}");
        assert_eq!((saved.how, lost(&saved)), (How::Woven, vec![]));
    }
}

#[test]
fn a_new_paragraph_takes_no_forgotten_look_from_the_one_after_it() {
    let said = |look: &str, text: &str| held(look, &format!("<w:t>{text}</w:t>"));
    let odd = said("<w:rPr><w:b odd=\"1\"/></w:rPr>", "last");
    let engine = Engine::new(&[" odd=\"1\""]);
    let original = word(&format!("{}{odd}", said(BOLD, "first")));
    let new = said(BOLD, "new");
    let last = said(BOLD, "last");
    let saved = engine.save(&original, |parts| {
        swap(parts, MAIN, &last, &format!("{new}{last}"));
    });
    let wanted = document(&format!("{}{new}{odd}", said(BOLD, "first")));
    assert_eq!(text_of(&unzip(&saved.bytes), MAIN), wanted);
    assert_eq!((saved.how, lost(&saved)), (How::Woven, vec![]));
}

#[test]
fn new_text_takes_no_forgotten_look_from_deep_inside_its_paragraph() {
    let tagged = |look: &str| {
        format!("<w:smartTag><w:hyperlink><w:r>{look}<w:t>link</w:t></w:r></w:hyperlink></w:smartTag></w:p>")
    };
    let odd = tagged("<w:rPr><w:b odd=\"1\"/></w:rPr>");
    let new = format!("<w:p><w:r>{BOLD}<w:t>new</w:t></w:r>");
    let engine = Engine::new(&[" odd=\"1\""]);
    let edit = |parts: &mut Parts| {
        let plain = tagged(BOLD);
        swap(parts, MAIN, &format!("<w:p>{plain}"), &format!("{new}{plain}"));
    };
    let saved = engine.save(&word(&format!("<w:p>{odd}")), edit);
    let main = text_of(&unzip(&saved.bytes), MAIN).to_owned();
    let new = new.replace("<w:t>", "<w:t xml:space=\"preserve\">");
    assert_eq!(main, document(&format!("{new}{odd}")));
    assert_eq!((saved.how, lost(&saved)), (How::Woven, vec![]));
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
