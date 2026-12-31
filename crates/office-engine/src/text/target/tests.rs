// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic, clippy::arithmetic_side_effects)]
use super::*;
use office_core::numbers::whole;
use std::io::Write;
use wordcraft_engine::doc::props::CharProps;
use wordcraft_engine::doc::Document;
use wordcraft_engine::Session;
use wordcraft_layout::ViewMode;

const REACH: f64 = 12.0;

fn view_of(document: Document, width: f32) -> TextView {
    let mut session = Session::new(document);
    session.view.mode = ViewMode::Web;
    session.view.web_width = width;
    let layout = session.layout();
    TextView::new(session.doc, layout, None)
}

pub fn opened(name: &str, width: f32) -> TextView {
    let path = format!("{}/../../tests/documents/{name}", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(path).unwrap();
    view_of(wordcraft_engine::io::open_bytes(name, &bytes).unwrap(), width)
}

const NAMES: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

fn part(root: &str, content: &str) -> String {
    format!("<w:{root} {NAMES}>{content}</w:{root}>")
}

fn linked(number: usize, address: &str) -> String {
    let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
    format!(r#"<Relationship Id="l{number}" Type="{kind}" Target="{address}" TargetMode="External"/>"#)
}

fn related(name: &str) -> String {
    let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    format!(r#"<Relationship Id="{name}" Type="{kind}/{name}" Target="{name}.xml"/>"#)
}

pub fn written(body: &str, notes: &str, links: &[&str]) -> TextView {
    let word = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let parts = ["footnotes", "endnotes", "numbering", "styles"];
    let kinds = parts
        .map(|name| format!(r#"<Override PartName="/word/{name}.xml" ContentType="{word}.{name}+xml"/>"#));
    let relations = |content: &str| {
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{content}</Relationships>"#
        )
    };
    let links: String = links
        .iter()
        .enumerate()
        .map(|(at, address)| linked(at, address))
        .collect();
    let main = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
    let level = |at: usize, format: &str, more: &str| {
        format!(
            r#"<w:lvl w:ilvl="{at}"><w:start w:val="1"/><w:numFmt w:val="{format}"/>{more}<w:lvlText w:val="%{}."/></w:lvl>"#,
            at + 1
        )
    };
    let nothing = r#"<w:suff w:val="nothing"/>"#;
    let lists = [
        level(0, "decimal", "") + &level(1, "decimal", nothing),
        level(0, "bullet", ""),
    ];
    let lists: String = (1..)
        .zip(lists)
        .map(|(id, levels)| format!(r#"<w:abstractNum w:abstractNumId="{id}">{levels}</w:abstractNum>"#))
        .collect::<Vec<_>>()
        .concat();
    let numbers = r#"<w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="2"/></w:num>"#;
    let styles = r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
        <w:style w:type="paragraph" w:styleId="H"><w:name w:val="heading 1"/><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr><w:outlineLvl w:val="0"/></w:pPr></w:style>
        <w:style w:type="character" w:styleId="Gone"><w:name w:val="Gone"/><w:rPr><w:vanish/></w:rPr></w:style>"#;
    let files = [
        (
            "[Content_Types].xml",
            format!(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="{word}.document.main+xml"/>{}</Types>"#,
                kinds.concat()
            ),
        ),
        (
            "_rels/.rels",
            relations(&format!(
                r#"<Relationship Id="d" Type="{main}" Target="word/document.xml"/>"#
            )),
        ),
        (
            "word/_rels/document.xml.rels",
            relations(&(parts.map(related).concat() + &links)),
        ),
        (
            "word/document.xml",
            part("document", &format!("<w:body>{body}</w:body>")),
        ),
        ("word/footnotes.xml", part("footnotes", notes)),
        (
            "word/endnotes.xml",
            part("endnotes", &notes.replace("footnote", "endnote")),
        ),
        (
            "word/numbering.xml",
            part("numbering", &format!("{lists}{numbers}")),
        ),
        ("word/styles.xml", part("styles", styles)),
    ];
    let mut file = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, content) in files {
        file.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        file.write_all(content.as_bytes()).unwrap();
    }
    let bytes = file.finish().unwrap().into_inner();
    view_of(wordcraft_engine::io::open_bytes("a.docx", &bytes).unwrap(), 360.0)
}

pub fn run(words: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{words}</w:t></w:r>"#)
}

pub fn styled_run(props: &str, words: &str) -> String {
    format!(r#"<w:r><w:rPr>{props}</w:rPr><w:t xml:space="preserve">{words}</w:t></w:r>"#)
}

pub fn deleted(words: &str) -> String {
    format!(
        r#"<w:del w:id="9" w:author="A" w:date="2026-01-01T00:00:00Z"><w:r><w:delText xml:space="preserve">{words}</w:delText></w:r></w:del>"#
    )
}

pub fn paragraph(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

fn hyperlink(number: usize, content: &str) -> String {
    format!(r#"<w:hyperlink r:id="l{number}">{content}</w:hyperlink>"#)
}

fn footnote(id: u32, content: &str) -> String {
    format!(r#"<w:footnote w:id="{id}">{content}</w:footnote>"#)
}

fn note_mark(id: u32) -> String {
    format!(r#"<w:r><w:footnoteReference w:id="{id}"/></w:r>"#)
}

fn listed(view: &TextView) -> Vec<(u8, String)> {
    let titles = view.titles().into_iter();
    titles.map(|title| (title.level, title.text)).collect()
}

fn guide() -> TextView {
    opened("guide.docx", 360.0)
}

fn words(view: &TextView, paragraph: &str, words: &str) -> Vec<Area> {
    let story = StoryRef::Body;
    for path in view.document.para_paths(story) {
        let text = &view.document.para(story, &path).unwrap().text;
        if let Some(start) = text.find(words).filter(|_| text.contains(paragraph)) {
            let at = |off| Pos::new(story, path.clone(), off);
            return view.areas(0, &at(start), &at(start + words.len()));
        }
    }
    panic!("no {words} in {paragraph}");
}

fn middle(area: &Area) -> (f64, f64) {
    (area.x + area.width / 2.0, area.y + area.height / 2.0)
}

fn link(view: &TextView, paragraph: &str, text: &str) -> Link {
    let at = middle(&words(view, paragraph, text)[0]);
    match view.target(0, at, REACH) {
        Some((Target::Link(link), _)) => link,
        other => panic!("{text}: {other:?}"),
    }
}

fn marks(view: &TextView) -> Vec<Area> {
    let mut marks = Vec::new();
    for path in view.document.para_paths(StoryRef::Body) {
        let paragraph = view.document.para(StoryRef::Body, &path).unwrap();
        for (off, object) in paragraph.objects_with_offsets() {
            if matches!(object, InlineObject::NoteRef { .. }) {
                let at = Mark::exactly(Pos::new(StoryRef::Body, path.clone(), off));
                marks.extend(view.shown_at(&at));
            }
        }
    }
    marks
}

fn note(view: &TextView, at: (f64, f64)) -> Option<(String, Vec<String>)> {
    match view.target(0, at, REACH)? {
        (Target::Note { label, paragraphs }, _) => {
            let line = |pieces: &Vec<Piece>| pieces.iter().map(|piece| piece.words.as_str()).collect();
            Some((label, paragraphs.iter().map(line).collect()))
        }
        (Target::Link(_), _) => None,
    }
}

#[test]
fn a_link_is_found_under_the_finger_with_its_address_and_words() {
    let view = guide();
    let web = |address: &str, host: &str, named: Option<&str>| Link::Web {
        address: address.to_owned(),
        host: host.to_owned(),
        named: named.map(str::to_owned),
    };
    let lines = "The larch comes from";
    assert_eq!(
        link(&view, lines, "Virtanen"),
        web(
            "https://www.saha-virtanen.example/larch?lang=en",
            "www.saha-virtanen.example",
            None
        )
    );
    assert_eq!(
        link(&view, lines, "www.saha"),
        web(
            "https://larch-offers.example/saha-virtanen",
            "larch-offers.example",
            Some("www.saha-virtanen.example")
        )
    );
    assert!(matches!(link(&view, lines, "site"), Link::Hidden { .. }));
    assert!(matches!(link(&view, lines, "file"), Link::Unknown { .. }));
    assert!(matches!(link(&view, "Questions", "Aino"), Link::Mail { .. }));
    assert_eq!(link(&view, "Questions", "Costs"), Link::Place("Costs".to_owned()));
}

#[test]
fn text_beside_a_link_is_no_link() {
    let view = guide();
    for text in ["larch comes", "not from", "are not"] {
        let at = middle(&words(&view, "The larch comes from", text)[0]);
        assert_eq!(view.target(0, at, REACH), None, "{text}");
    }
    let last = words(&view, "Questions", "Costs.")[0];
    assert_eq!(
        view.target(0, (last.right() + 30.0, middle(&last).1), REACH),
        None
    );
}

#[test]
fn a_note_mark_can_be_missed_by_a_little_and_shows_its_text() {
    let view = guide();
    let marks = marks(&view);
    assert_eq!(marks.len(), 3);
    let first = (
        "1".to_owned(),
        vec![
            "Saha Virtanen asks 14.50 € a metre and Lakeside Boats 16.20 €. Both prices include tax & delivery to the <slipway>.".to_owned(),
            "Saha Virtanen’s price list holds until 31 January.".to_owned(),
        ],
    );
    assert_eq!(note(&view, middle(&marks[0])), Some(first));
    let (x, y) = middle(&marks[1]);
    let half = marks[1].height / 2.0;
    let farthest = i32::try_from(whole(half + REACH - 1.0)).unwrap();
    for down in -farthest..=farthest {
        let found = note(&view, (x, y + f64::from(down)));
        assert_eq!(found.unwrap_or_default().0, "2", "{down}");
    }
    assert_eq!(note(&view, (x - marks[1].width / 2.0 - REACH - 1.0, y)), None);
    assert_eq!(note(&view, (x, y - half - REACH - 1.0)), None);
    let end = note(&view, middle(&marks[2])).unwrap();
    assert_eq!(end, ("i".to_owned(), vec!["See the yearly report.".to_owned()]));
}

#[test]
fn a_link_in_a_note_is_told_apart_from_its_words() {
    let view = guide();
    let (target, _) = view.target(0, middle(&marks(&view)[0]), REACH).unwrap();
    let Target::Note { paragraphs, .. } = target else {
        panic!("not a note");
    };
    let linked: Vec<_> = paragraphs[1]
        .iter()
        .filter(|piece| piece.link.is_some())
        .collect();
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].words, "price list");
    assert!(matches!(&linked[0].link, Some(Link::Web { host, .. }) if host == "www.saha-virtanen.example"));
}

#[test]
fn headings_are_listed_with_numbers_and_places() {
    let view = guide();
    let titles = view.titles();
    let listed: Vec<_> = titles
        .iter()
        .map(|title| (title.level, title.text.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            (0, "1 Why now"),
            (1, "1.1 What broke last autumn"),
            (0, "2 What we will do"),
            (1, "2.1 Lifting the old deck"),
            (2, "2.1.1 Brackets and screws"),
            (0, "3 Costs"),
            (1, "3.1 If prices rise"),
        ]
    );
    for title in &titles {
        let words = title.text.split_once(' ').unwrap().1;
        assert!((title.y - words_top(&view, words)).abs() < 1e-9, "{words}");
    }
}

fn words_top(view: &TextView, heading: &str) -> f64 {
    let story = StoryRef::Body;
    let paths = view.document.para_paths(story);
    let same = |path: &&_| view.document.para(story, path).unwrap().plain_text().trim() == heading;
    let path = paths.iter().rev().find(same).unwrap();
    view.layout
        .caret(&Pos::new(story, path.clone(), 0))
        .unwrap()
        .top
        .into()
}

#[test]
fn a_bookmark_leads_to_its_heading_and_knows_the_one_above() {
    let view = guide();
    let costs = view.bookmark("costs").unwrap();
    let titles = view.titles();
    assert!((view.shown_at(&costs)[0].y - titles[5].y).abs() < 1e-9);
    assert_eq!(view.title_above(&costs), "3 Costs");
    assert_eq!(view.bookmark("Gone"), None);
    let top = view.bookmark("_top").unwrap();
    assert_eq!(
        (view.title_above(&top), view.point(&top).unwrap().1 < titles[0].y),
        ("", true)
    );
    let later = view.mark(0, 100.0, titles[6].y - 20.0).unwrap();
    assert_eq!(view.title_above(&later), "3 Costs");
}

#[test]
fn a_place_shows_its_whole_heading_or_its_line() {
    let view = opened("guide.docx", 144.0);
    let titles = view.titles();
    let heading = view.mark(0, 20.0, titles[1].y + 5.0).unwrap();
    assert!(view.shown_at(&heading).len() > 1);
    let below = view.shown_at(&view.mark(0, 60.0, titles[2].y - 40.0).unwrap());
    assert_eq!(below.len(), 1);
}

#[test]
fn a_reference_to_a_bookmark_is_a_link_only_when_it_asks_to_be() {
    let field = |instr: &str| InlineObject::Field {
        instr: instr.to_owned(),
        result: "Costs".to_owned(),
        locked: false,
        dirty: false,
        code: false,
        form: String::new(),
    };
    assert_eq!(reference(&field("REF Costs \\h")).as_deref(), Some("#Costs"));
    assert_eq!(reference(&field("pageref Costs \\h")).as_deref(), Some("#Costs"));
    for instr in ["REF Costs", "PAGE \\h", "REF \\h"] {
        assert_eq!(reference(&field(instr)), None, "{instr}");
    }
    let mut document = Document::from_text("See ");
    let end = document.end_of(StoryRef::Body);
    document
        .insert_object(&end, field("REF Costs \\h"), &CharProps::default())
        .unwrap();
    let view = view_of(document, 360.0);
    let caret = view.layout.caret(&end).unwrap();
    let at = (f64::from(caret.x) + 8.0, f64::from(caret.top) + 5.0);
    assert_eq!(
        view.target(0, at, REACH).map(|(target, _)| target),
        Some(Target::Link(Link::Place("Costs".to_owned())))
    );
}

#[test]
fn a_note_mark_in_a_line_between_two_probes_is_found() {
    for width in [200.0, 212.0, 230.0, 260.0] {
        let view = opened("guide.docx", width);
        let mark = marks(&view)[1];
        for reach in [8.0, 13.0, 16.0] {
            for down in -8..=8 {
                let at = (
                    mark.x + mark.width / 2.0,
                    mark.y + mark.height / 2.0 + f64::from(down),
                );
                assert!(
                    view.target(0, at, reach).is_some(),
                    "{down} from it at {width}, reach {reach}"
                );
            }
        }
    }
}

#[test]
fn deleted_and_hidden_words_are_not_shown_as_text() {
    let gone = deleted("old ")
        + &styled_run("<w:vanish/>", "secret ")
        + &styled_run(r#"<w:rStyle w:val="Gone"/>"#, "quiet ");
    let title = |content: &str| paragraph(&format!(r#"<w:pPr><w:pStyle w:val="H"/></w:pPr>{content}"#));
    let body = title(&(run("New ") + &gone + &run("prices")))
        + &title(&gone)
        + &paragraph(&(run("Read") + &note_mark(1)));
    let view = written(
        &body,
        &footnote(1, &paragraph(&(run("Since ") + &gone + &run("May")))),
        &[],
    );
    assert_eq!(listed(&view), [(0, "1. New prices".to_owned())]);
    assert_eq!(
        note(&view, middle(&marks(&view)[0])),
        Some(("1".to_owned(), vec!["Since May".to_owned()]))
    );
}

#[test]
fn a_link_that_shows_only_part_of_an_address_is_judged_by_all_of_it() {
    let halves = |between: &str| {
        paragraph(
            &(hyperlink(0, &run("www.saha"))
                + between
                + &hyperlink(1, &run(".example/a"))
                + &run(", b.example")),
        )
    };
    let links = ["https://evil.example/", "https://evil.example/2"];
    let mark = r#"<w:bookmarkStart w:id="1" w:name="a"/><w:bookmarkEnd w:id="1"/>"#.to_owned();
    for between in [
        String::new(),
        deleted(" x "),
        styled_run("<w:vanish/>", " x "),
        mark,
    ] {
        let view = written(&halves(&between), "", &links);
        for words in ["www.saha", ".example/a"] {
            let Link::Web { named, .. } = link(&view, "www", words) else {
                panic!("not a web link");
            };
            assert_eq!(named.as_deref(), Some("www.saha.example"), "{words} {between}");
        }
    }
    let bold = hyperlink(0, &(run("www.saha") + &styled_run("<w:b/>", ".example")));
    let view = written(&paragraph(&(bold + &run(", b.example"))), "", &links);
    assert!(
        matches!(link(&view, "www", "www.saha"), Link::Web { named: Some(name), .. } if name == "www.saha.example")
    );
}

#[test]
fn a_note_mark_in_a_link_opens_the_note_and_the_words_the_link() {
    let inside = note_mark(1) + &run("The whole price list");
    let view = written(
        &paragraph(&hyperlink(0, &inside)),
        &footnote(1, &paragraph(&run("Of May"))),
        &["https://saha.example/"],
    );
    assert!(note(&view, middle(&marks(&view)[0])).is_some());
    assert!(matches!(link(&view, "whole", "price list"), Link::Web { .. }));
}

#[test]
fn an_empty_link_is_no_link_and_the_nearest_of_two_is_taken() {
    let body = paragraph(
        &(hyperlink(0, &run("blank")) + &run(" ") + &hyperlink(1, &run("one")) + &hyperlink(2, &run("two"))),
    );
    let view = written(&body, "", &[" ", "https://one.example/", "https://two.example/"]);
    let hosts = ["one", "two"].map(|words| match link(&view, "blank", words) {
        Link::Web { host, .. } => host,
        other => panic!("{other:?}"),
    });
    assert_eq!(hosts, ["one.example", "two.example"]);
    assert_eq!(
        view.target(0, middle(&words(&view, "blank", "blank")[0]), REACH),
        None
    );
    let last = words(&view, "blank", "two")[0];
    let beside = |by: f64| {
        view.target(0, (last.right() + by, middle(&last).1), REACH)
            .is_some()
    };
    assert_eq!(
        (beside(REACH * LINK_REACH - 0.5), beside(REACH * LINK_REACH + 0.5)),
        (true, false)
    );
}

#[test]
fn a_link_over_two_lines_is_one_link() {
    let long =
        run("the price list of all the planks and boards that the saw mill by the lake sells in winter");
    let view = written(&paragraph(&hyperlink(0, &long)), "", &["https://saha.example/"]);
    let areas = words(
        &view,
        "price",
        "the price list of all the planks and boards that the saw mill by the lake sells in winter",
    );
    assert!(areas.len() > 1);
    for area in areas {
        assert!(view.target(0, middle(&area), REACH).is_some(), "{area:?}");
    }
}

#[test]
fn a_long_note_ends_after_a_while() {
    let line = paragraph(&run(&"word ".repeat(1000)));
    let view = written(
        &paragraph(&(run("a") + &note_mark(1))),
        &footnote(1, &line.repeat(9)),
        &[],
    );
    let (_, lines) = note(&view, middle(&marks(&view)[0])).unwrap();
    let length: usize = lines.iter().map(|line| line.chars().count()).sum();
    assert_eq!((lines.len(), length), (4, LONGEST_NOTE));
}

#[test]
fn a_note_keeps_its_own_mark() {
    let custom = r#"<w:r><w:footnoteReference w:customMarkFollows="1" w:id="1"/><w:t>*</w:t></w:r>"#;
    let view = written(
        &paragraph(&(run("a") + custom)),
        &footnote(1, &paragraph(&run("b"))),
        &[],
    );
    assert_eq!(note(&view, middle(&marks(&view)[0])).unwrap().0, "*");
}

#[test]
fn a_bookmark_in_an_empty_paragraph_still_has_a_place() {
    let mark = |name: &str, id: u32| {
        format!(r#"<w:bookmarkStart w:id="{id}" w:name="{name}"/><w:bookmarkEnd w:id="{id}"/>"#)
    };
    let empty =
        |name: &str, id: u32, props: &str| paragraph(&format!("<w:pPr>{props}</w:pPr>{}", mark(name, id)));
    let body = empty("a", 1, "")
        + &paragraph(&run("one"))
        + &empty("A", 2, r#"<w:outlineLvl w:val="0"/>"#)
        + &paragraph(&run("two"));
    let view = written(&body, "", &[]);
    let places = ["_top", "a", "A"].map(|name| view.shown_at(&view.bookmark(name).unwrap()));
    let ys: Vec<f64> = places.iter().map(|areas| areas[0].y).collect();
    assert!((ys[0] - ys[1]).abs() < 1e-9);
    assert!(ys[1] < ys[2], "{ys:?}");
    assert!(places.iter().all(|areas| areas[0].height > 5.0));
}

#[test]
fn headings_are_numbered_as_in_the_text() {
    let direct = |props: &str, words: &str| paragraph(&format!("<w:pPr>{props}</w:pPr>{}", run(words)));
    let list = |num: u32, level: u32| {
        format!(r#"<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{num}"/></w:numPr>"#)
    };
    let outline = |level: u32| format!(r#"<w:outlineLvl w:val="{level}"/>"#);
    let heading = r#"<w:pStyle w:val="H"/>"#;
    let body = [
        direct(heading, "styled"),
        direct(&list(1, 0), "counts but is no heading"),
        direct(heading, "after it"),
        direct(&(heading.to_owned() + &list(0, 0)), "without a number"),
        direct(&(list(1, 1) + &outline(1)), "no gap"),
        direct(&(list(2, 0) + &outline(8)), "bullet"),
        direct(&outline(9), "text"),
        direct(&(heading.to_owned() + &outline(9)), "made text"),
        direct(heading, " "),
        direct(heading, &"x".repeat(300)),
    ];
    let expected = [
        (0, "1. styled".to_owned()),
        (0, "3. after it".to_owned()),
        (0, "without a number".to_owned()),
        (1, "1.no gap".to_owned()),
        (8, "bullet".to_owned()),
        (0, format!("6. {}", "x".repeat(200))),
    ];
    assert_eq!(listed(&written(&body.concat(), "", &[])), expected);
}

#[test]
fn a_linked_picture_is_a_link_without_words() {
    let path = format!(
        "{}/../../tests/documents/pictures.docx",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut document = wordcraft_engine::io::open_bytes("a.docx", &std::fs::read(path).unwrap()).unwrap();
    let story = StoryRef::Body;
    let is_picture = |object: &InlineObject| object.frame().is_some();
    let paths = document.para_paths(story);
    let holds = |path: &&_| document.para(story, path).unwrap().objects.iter().any(is_picture);
    let path = paths.iter().find(holds).unwrap().clone();
    for run in &mut document.para_mut(story, &path).unwrap().runs {
        run.props.link = Some("https://saha.example/".to_owned());
    }
    let view = view_of(document, 360.0);
    let paragraph = view.document.para(story, &path).unwrap();
    let off = paragraph
        .objects_with_offsets()
        .find(|(_, object)| is_picture(object))
        .unwrap()
        .0;
    let at = |off| Pos::new(story, path.clone(), off);
    let area = view.areas(0, &at(off), &at(off + OBJ.len_utf8()))[0];
    let (target, mark) = view.target(0, middle(&area), REACH).unwrap();
    assert!(matches!(target, Target::Link(Link::Web { named: None, .. })));
    assert_eq!(mark.at.off, off);
}

fn table(props: &str, cells: &[String]) -> String {
    let width = 9000 / cells.len();
    let grid = format!(r#"<w:gridCol w:w="{width}"/>"#).repeat(cells.len());
    let cell = |content: &String| format!("<w:tc>{}</w:tc>", paragraph(content));
    let row: String = cells.iter().map(cell).collect();
    format!("<w:tbl><w:tblPr>{props}</w:tblPr><w:tblGrid>{grid}</w:tblGrid><w:tr>{row}</w:tr></w:tbl><w:p/>")
}

fn lines_of(view: &TextView, word: &str) -> Vec<Area> {
    words(view, word, word)
}

#[test]
fn a_long_word_that_fits_beside_the_other_column_stays_whole_and_as_large() {
    let word = "Versicherungsgesellschaften";
    let sentence = run("This column holds a long sentence of short words that wraps over some lines");
    let plain = written(&paragraph(&run(word)), "", &[]);
    for props in ["", r#"<w:tblLayout w:type="fixed"/>"#] {
        let view = written(&table(props, &[run(word), sentence.clone()]), "", &[]);
        let areas = lines_of(&view, word);
        assert_eq!(areas.len(), 1, "{props}");
        assert!(
            (areas[0].height - lines_of(&plain, word)[0].height).abs() < 1e-9,
            "{props}"
        );
    }
}

#[test]
fn a_fixed_table_whose_words_fit_keeps_its_columns() {
    let fixed = r#"<w:tblLayout w:type="fixed"/>"#;
    let cells = |first: &str| [run(first), run("second")];
    let second = |first: &str| lines_of(&written(&table(fixed, &cells(first)), "", &[]), "second")[0].x;
    assert!((second("a") - second("somewhat longer words")).abs() < 1e-9);
}

#[test]
fn an_indented_table_keeps_its_words_whole() {
    let names = [
        "September",
        "Septembra",
        "Septembre",
        "Septembro",
        "Settembre",
        "Setembrox",
    ];
    let cells = names.map(run);
    let view = written(&table(r#"<w:tblInd w:w="1600" w:type="dxa"/>"#, &cells), "", &[]);
    for name in names {
        assert_eq!(lines_of(&view, name).len(), 1, "{name}");
    }
}

#[test]
fn words_written_from_right_to_left_shrink_with_their_table() {
    let word = "\u{5e1}\u{5e4}\u{5d8}\u{5de}\u{5d1}\u{5e8}";
    let rtl = styled_run(r#"<w:rtl/><w:szCs w:val="40"/>"#, word);
    let height = |body: String| lines_of(&written(&body, "", &[]), word)[0].height;
    let alone = height(paragraph(&rtl));
    let many = height(table("", &vec![rtl; 9]));
    assert!(many < alone * 0.9, "{many} {alone}");
}

#[test]
fn an_address_beside_a_link_is_not_taken_for_its_words() {
    let named = |before: &str, words: &str, after: &str| {
        let body = paragraph(&(run(before) + &hyperlink(0, &run(words)) + &run(after)));
        let view = written(&body, "", &["https://evil.example/"]);
        match link(&view, words, words) {
            Link::Web { named, .. } => named,
            other => panic!("{other:?}"),
        }
    };
    for (before, words, after) in [
        ("saha.example、次は", "ここ", "。"),
        ("saha.example/", "larch", ""),
        ("saha.example ", "larch", " saha.example"),
    ] {
        assert_eq!(named(before, words, after), None, "{before}");
    }
    assert_eq!(
        named("\u{202e}see ", "elpmaxe.ahas", "").as_deref(),
        Some("saha.example")
    );
    assert_eq!(
        named(&"-".repeat(3000), "saha.example", "").as_deref(),
        Some("saha.example")
    );
}

#[test]
fn a_note_full_of_links_keeps_its_words() {
    let both = hyperlink(0, &run("a")) + &hyperlink(1, &run("b"));
    let links = ["https://a.example/", "https://b.example/"];
    let view = written(
        &paragraph(&(run("a") + &note_mark(1))),
        &footnote(1, &paragraph(&both.repeat(400))),
        &links,
    );
    let marks = marks(&view);
    assert_eq!(note(&view, middle(&marks[0])).unwrap().1, ["ab".repeat(400)]);
}
