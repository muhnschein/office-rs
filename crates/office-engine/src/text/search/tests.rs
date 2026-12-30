// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used)]
use crate::search::{Found, Search};
use crate::text::target::tests::{deleted, opened, paragraph, run, styled_run, written};
use crate::text::{Target, TextView};
use office_core::search::{Query, MOST_HITS};
use office_core::tiles::Area;
use wordcraft_engine::doc::Document;

fn found(view: &TextView, word: &str) -> Found {
    let mut search = Search::of(&Query {
        word: word.to_owned(),
        ..Query::default()
    });
    view.search(&mut search);
    search.found
}

fn words_at(view: &TextView, area: &Area) -> String {
    let y = area.y + area.height / 2.0;
    let ends = ((area.x + 0.5, y), (area.right() - 0.5, y));
    view.words(0, ends.0, ends.1).unwrap().text
}

#[test]
fn every_place_of_a_word_is_found_and_marked() {
    let view = opened("guide.docx", 400.0);
    let wanted = view
        .document
        .plain_text(Default::default())
        .matches("crossbeams")
        .count();
    let found = found(&view, "crossbeams");
    assert!(wanted > 5);
    assert_eq!(found.hits.len(), wanted);
    assert!(!found.more);
    let mut above = 0.0;
    for hit in &found.hits {
        assert_eq!((hit.page, &hit.in_note, hit.areas.len()), (0, &None, 1));
        assert_eq!(words_at(&view, &hit.areas[0]), "crossbeams");
        assert!(hit.areas[0].y > above);
        above = hit.areas[0].y;
    }
}

#[test]
fn hits_in_notes_follow_those_in_the_text_and_point_at_their_mark() {
    let view = opened("guide.docx", 400.0);
    let found = found(&view, "virtanen's");
    assert_eq!((found.hits.len(), found.notes.len()), (1, 1));
    let found = self::found(&view, "virtanen");
    let in_notes: Vec<_> = found.hits.iter().filter_map(|hit| hit.in_note.as_ref()).collect();
    assert_eq!(in_notes.len(), 2);
    assert!(found.hits.len() > 2 && found.hits[0].in_note.is_none());
    assert!(found.hits[found.hits.len() - 2].in_note.is_some());
    assert_eq!([in_notes[0].paragraph, in_notes[1].paragraph], [0, 1]);
    for note in in_notes {
        let words: String = found.notes[note.note][note.paragraph]
            .iter()
            .map(|piece| piece.words.as_str())
            .collect();
        let letters = words.chars().skip(note.letters.start).take(note.letters.len());
        assert_eq!(letters.collect::<String>(), "Virtanen");
    }
    let mark = &found.hits.last().unwrap().areas[0];
    let middle = (mark.x + mark.width / 2.0, mark.y + mark.height / 2.0);
    let (target, _) = view.target(0, middle, 1.0).unwrap();
    assert!(matches!(target, Target::Note { label, .. } if label == "1"));
    assert_eq!(self::found(&view, "yearly report").hits.len(), 1);
}

#[test]
fn words_nobody_sees_are_not_found_and_do_not_split_others() {
    let hidden = styled_run("<w:vanish/>", "secret");
    let body = [
        paragraph(&(run("lar") + &hidden + &styled_run("<w:b/>", "ch deck"))),
        paragraph(&hidden),
        paragraph(&deleted("gone")),
        paragraph(&(run("co\u{ad}op") + &run(" a\u{a0}b"))),
    ];
    let view = written(&body.concat(), "", &[]);
    for (word, count) in [
        ("larch", 1),
        ("secret", 0),
        ("gone", 0),
        ("coop a b", 1),
        ("arch d", 1),
    ] {
        assert_eq!(found(&view, word).hits.len(), count, "{word}");
    }
}

#[test]
fn text_in_boxes_and_cells_is_found_in_its_order() {
    let view = opened("objects.docx", 400.0);
    assert_eq!(found(&view, "last word").hits.len(), 2);
    let cells = found(&view, "with a few words").hits;
    assert_eq!(cells.len(), 8);
    let bottoms = |word: &str| found(&view, word).hits[0].areas[0].y;
    assert!(bottoms("wide as the paper") < bottoms("cell 0") && bottoms("cell 0") < bottoms("cell 7"));
}

#[test]
fn an_endless_number_of_hits_is_cut_off_and_says_so() {
    let view = |letters: usize| {
        let mut session = wordcraft_engine::Session::new(Document::from_text(&"a ".repeat(letters)));
        session.view.mode = wordcraft_layout::ViewMode::Web;
        let layout = session.layout();
        TextView::new(session.doc, layout, None)
    };
    let all = found(&view(MOST_HITS), "a");
    assert_eq!((all.hits.len(), all.more), (MOST_HITS, false));
    let cut = found(&view(MOST_HITS + 1), "a");
    assert_eq!((cut.hits.len(), cut.more), (MOST_HITS, true));
}
