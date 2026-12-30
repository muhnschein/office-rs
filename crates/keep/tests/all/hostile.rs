// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::charts::{chart, drawn, BEFORE, CHART};
use crate::common::*;
use crate::sheets::*;
use keep::How;

#[test]
fn titles_inside_titles_are_read_once_each() {
    let (deep, letters) = (120, "x".repeat(4_000));
    let nest = |inside: &str| {
        let open = "<c:title>".repeat(deep) + &"<a:t>".repeat(deep);
        format!(
            "{open}{inside}{}{}",
            "</a:t>".repeat(deep),
            "</c:title>".repeat(deep)
        )
    };
    let original = drawn(&chart("", &nest(&letters), BEFORE));
    let saved = Engine::default().save(&original, |parts| swap(parts, CHART, "One!$A$1", "Two!$A$1"));
    assert_eq!(saved.how, How::Woven);
    assert!(text_of(&unzip(&saved.bytes), CHART).contains("Two!$A$1"));
}

#[test]
fn a_long_range_with_many_rules_is_not_copied_for_each() {
    let rule =
        |at: usize| format!("<cfRule type=\"expression\" priority=\"{at}\"><formula>1</formula></cfRule>");
    let group = |range: &str, rules: &str| {
        format!("<conditionalFormatting sqref=\"{range}\">{rules}</conditionalFormatting>")
    };
    let data = row(1, &number("A1", 1));
    for (ranges, how) in [(300, How::Woven), (30_000, How::EngineOnly)] {
        let range = |first: &str| format!("{first}{}", " B1".repeat(ranges));
        let apart = |first: &str| -> String { (1..=40).map(|at| group(&range(first), &rule(at))).collect() };
        let together = group(&range("A1"), &(1..=40).map(rule).collect::<String>());
        let engine = Engine::default().turning(&together, &apart("A1"));
        let saved = engine.save(&book(&data, &together), |parts| {
            put(parts, SHEET1, &sheet(&data, &apart("A2")));
        });
        assert_eq!(saved.how, how, "{ranges}");
        assert!(text_of(&unzip(&saved.bytes), SHEET1).contains("\"A2 B1"));
    }
}

#[test]
fn a_huge_paragraph_is_replaced_as_a_whole() {
    let line = |text: &str| format!("<w:p w:rsidR=\"1\"><w:r><w:t>{text}</w:t></w:r></w:p>");
    let most = 1 << 19;
    for (length, kept) in [(most, true), (most + 1, false)] {
        let text = "x".repeat(length - line("").len());
        let engine = Engine::new(&[" w:rsidR=\"1\""]);
        let saved = engine.save(&word(&line(&text)), |parts| {
            swap(parts, "word/document.xml", ">xxx", ">yxx");
        });
        assert_eq!(saved.how, How::Woven);
        let got = unzip(&saved.bytes);
        let got = text_of(&got, "word/document.xml");
        assert!(got.contains("yxx"));
        assert_eq!(got.contains("rsidR"), kept, "{length}");
    }
}
