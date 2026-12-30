// SPDX-License-Identifier: LGPL-2.1-or-later
use std::cell::Cell;

use crate::charts::{chart, drawn, BEFORE};
use crate::common::*;
use crate::sheets::*;
use keep::{How, Kind};

const NOTES: &str = "word/comments.xml";

fn commented(comments: usize, body: &str) -> Vec<u8> {
    let mut parts = word(&format!("<w:p><w:r><w:t>{body}</w:t></w:r></w:p>"));
    let all = "<w:comment w:id=\"1\"/>".repeat(comments);
    put(
        &mut parts,
        NOTES,
        &format!("<w:comments xmlns:w=\"{W}\">{all}</w:comments>"),
    );
    let links = rels(&[("rId1", "comments", "comments.xml")]);
    put(&mut parts, "word/_rels/document.xml.rels", &links);
    zip(&parts)
}

#[test]
fn what_the_person_adds_hides_no_loss() {
    let original = commented(1, "a footer the engine drops");
    let baseline = commented(0, "");
    let reopen = |bytes: &[u8]| (bytes == original.as_slice()).then(|| baseline.clone());
    let all = [(Kind::Text, 21), (Kind::Comments, 1), (Kind::Formatting, 1)];
    for (comments, body) in [(0, "x"), (1, "x"), (3, &"much more ".repeat(9))] {
        let saved = keep::save(&original, commented(comments, body), usize::MAX, &reopen);
        assert_eq!(saved.how, How::EngineOnly);
        assert_eq!(lost(&saved), all, "{comments} {body}");
    }
}

#[test]
fn links_no_one_can_read_make_the_losses_unknown() {
    let mut original = word("<w:p/>");
    put(&mut original, "word/_rels/document.xml.rels", "<Relationships");
    let saved = keep::save(&zip(&original), zip(&word("<w:p/>")), usize::MAX, &|_| None);
    assert_eq!(lost(&saved), [(Kind::Unknown, 1), (Kind::Formatting, 1)]);
}

#[test]
fn a_chart_that_goes_with_its_drawing_is_reported() {
    let mut original = drawn(&chart("", "", BEFORE));
    swap(
        &mut original,
        "xl/drawings/drawing1.xml",
        "<chart",
        "<twoCellAnchor/><chart",
    );
    let make = |value: u32| zip(&book(&row(1, &number("A1", value)), ""));
    let (first, baseline, edited) = (zip(&original), make(1), make(2));
    for (refused, how) in [(2, How::PartsReplaced), (3, How::EngineOnly)] {
        let asked = Cell::new(0);
        let reopen = |bytes: &[u8]| {
            if bytes == first.as_slice() {
                return Some(baseline.clone());
            }
            asked.set(asked.get() + usize::from(bytes != edited.as_slice()));
            Some(if bytes != edited.as_slice() && asked.get() <= refused {
                baseline.clone()
            } else {
                edited.clone()
            })
        };
        let saved = keep::save(&first, edited.clone(), usize::MAX, &reopen);
        assert_eq!(saved.how, how);
        assert_eq!(
            lost(&saved),
            [(Kind::Drawings, 1), (Kind::Charts, 1), (Kind::Formatting, 1)]
        );
    }
}
