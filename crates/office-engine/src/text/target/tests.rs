// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic)]
use super::*;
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

fn opened(name: &str, width: f32) -> TextView {
    let path = format!("{}/../../tests/documents/{name}", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(path).unwrap();
    view_of(wordcraft_engine::io::open_bytes(name, &bytes).unwrap(), width)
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
    let farthest = (half + REACH - 1.0) as i32;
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
fn a_note_of_any_length_stays_readable() {
    let mut room = 5;
    let piece = |words: &str| Piece {
        words: words.to_owned(),
        link: None,
    };
    assert_eq!(
        shortened(vec![piece("  äöü"), piece(" ab")], &mut room),
        [piece("äöü"), piece(" a")]
    );
    assert_eq!((shortened(vec![piece("more")], &mut room), room), (Vec::new(), 0));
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
        assert_eq!(title.y, words_top(&view, words), "{words}");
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
    assert_eq!(view.shown_at(&costs)[0].y, titles[5].y);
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
        .insert_object(&end, field("REF Costs \\h"), &Default::default())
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
