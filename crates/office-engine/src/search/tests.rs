// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used)]
use super::*;

fn area(x: f64, y: f64) -> Area {
    Area::new(x, y, 10.0, 10.0)
}

fn hit(page: usize, x: f64, y: f64) -> Hit {
    Hit {
        page,
        areas: vec![area(x, y)],
        in_note: None,
    }
}

fn noted(page: usize, note: usize, letters: Range<usize>, areas: Vec<Area>) -> Hit {
    let in_note = Some(InNote {
        note,
        paragraph: 0,
        letters,
    });
    Hit { page, areas, in_note }
}

fn note(words: &[&str]) -> NoteText {
    let piece = |words: &&str| Piece {
        words: (*words).to_owned(),
        link: None,
    };
    vec![words.iter().map(piece).collect()]
}

fn sample() -> Found {
    Found {
        hits: vec![
            hit(0, 0.0, 100.0),
            hit(0, 50.0, 100.0),
            hit(0, 0.0, 300.0),
            noted(0, 0, 0..2, vec![area(80.0, 100.0)]),
            noted(0, 0, 6..8, vec![area(80.0, 100.0)]),
            hit(2, 0.0, 0.0),
            noted(2, 1, 1..2, Vec::new()),
        ],
        notes: vec![note(&["ab cd", " ab"]), note(&["xaz"])],
        more: false,
    }
}

#[test]
fn a_search_starts_at_the_place_in_view_and_goes_round() {
    let found = sample();
    let first = |page, x, y| found.first_from(page, (x, y));
    assert_eq!(first(0, 0.0, 0.0), 0);
    assert_eq!(first(0, 0.0, 109.0), 0);
    assert_eq!([first(0, 9.0, 105.0), first(0, 10.0, 105.0)], [0, 1]);
    assert_eq!([first(0, 60.0, 105.0), first(0, 0.0, 110.0)], [2, 2]);
    assert_eq!(first(0, 0.0, 310.0), 3);
    assert_eq!(first(1, 0.0, 0.0), 5);
    assert_eq!(first(2, 0.0, 10.0), 6);
    assert_eq!(first(3, 0.0, 0.0), 0);
    assert_eq!(Found::default().first_from(0, (0.0, 0.0)), 0);
}

#[test]
fn only_other_hits_in_view_are_marked_lightly() {
    let found = sample();
    let seen = |from, to, but| found.areas(0, &Area::new(0.0, from, 1000.0, to - from), but);
    assert_eq!(
        seen(0.0, 1000.0, 0),
        [area(50.0, 100.0), area(0.0, 300.0), area(80.0, 100.0)]
    );
    assert_eq!(
        seen(0.0, 1000.0, 3),
        [area(0.0, 100.0), area(50.0, 100.0), area(0.0, 300.0)]
    );
    assert_eq!(seen(110.0, 300.0, 0), []);
    assert_eq!(seen(109.0, 301.0, 1).len(), 3);
    let top = Area::new(0.0, 0.0, 9.0, 9.0);
    assert_eq!(found.areas(2, &top, 0), [area(0.0, 0.0)]);
    let columns = |x, width| found.areas(0, &Area::new(x, 0.0, width, 200.0), 99);
    assert_eq!(columns(10.0, 40.0), []);
    assert_eq!(columns(9.0, 42.0), [area(0.0, 100.0), area(50.0, 100.0)]);
}

#[test]
fn a_hit_at_the_same_spot_of_another_page_keeps_its_mark() {
    let found = Found {
        hits: vec![hit(0, 5.0, 7.0), hit(1, 5.0, 7.0), hit(1, 5.0, 7.0)],
        ..Found::default()
    };
    let marked = |page, but| found.areas(page, &Area::new(0.0, 0.0, 100.0, 100.0), but);
    assert_eq!(
        [marked(1, 0), marked(0, 1)],
        [[area(5.0, 7.0)], [area(5.0, 7.0)]].map(Vec::from)
    );
    assert_eq!(marked(1, 1), []);
}

#[test]
fn hits_side_by_side_share_one_mark() {
    let places = [
        (0.0, 0.0),
        (10.0, 0.0),
        (20.0, 0.0),
        (30.0, 0.0),
        (41.0, 0.0),
        (51.0, 9.0),
        (0.0, 9.0),
    ];
    let found = Found {
        hits: places.iter().map(|(x, y)| hit(0, *x, *y)).collect(),
        ..Found::default()
    };
    let wide = |x, width| Area::new(x, 0.0, width, 10.0);
    let all = Area::new(0.0, 0.0, 100.0, 100.0);
    assert_eq!(
        found.areas(0, &all, 1),
        [
            wide(0.0, 10.0),
            wide(20.0, 20.0),
            wide(41.0, 10.0),
            area(51.0, 9.0),
            area(0.0, 9.0)
        ]
    );
}

#[test]
fn a_note_knows_all_its_hits() {
    let found = sample();
    let (text, hits) = found.note_of(4).unwrap();
    assert_eq!(text, &found.notes[0]);
    let hits: Vec<_> = hits
        .iter()
        .map(|(hit, now)| (hit.letters.clone(), *now))
        .collect();
    assert_eq!(hits, [(0..2, false), (6..8, true)]);
    assert_eq!(found.note_of(6).unwrap().1.len(), 1);
    assert!(found.note_of(0).is_none() && found.note_of(99).is_none());
    assert_eq!(found.way_into_note(&found.hits[4]), Some((0, 0.75)));
    assert_eq!(found.way_into_note(&found.hits[0]), None);
}

#[test]
fn case_and_whole_words_narrow_a_search() {
    let count = |match_case, whole, text: &str| {
        let query = Query {
            word: "Ice".to_owned(),
            match_case,
            whole,
        };
        Search::of(&query).ranges(&Letters::of(text)).len()
    };
    let text = "Ice, price and ice";
    assert_eq!(count(false, false, text), 3);
    assert_eq!(count(true, false, text), 1);
    assert_eq!(count(false, true, text), 2);
    assert_eq!(count(true, true, "Iced Ice"), 1);
}

#[test]
fn a_cell_is_taken_whole_only_when_nothing_else_is_in_it() {
    let takes = |word: &str, whole, text: &str| {
        let query = Query {
            word: word.to_owned(),
            whole,
            match_case: false,
        };
        Search::of(&query).takes(text)
    };
    assert!(takes("ice", false, "Price") && !takes("ice", true, "Price"));
    assert!(!takes("ice", true, "Ice cold") && takes("ice cold", true, "Ice\u{a0}cold"));
    assert!(!takes("", false, "a") && !takes(" ", true, " "));
}

#[test]
fn only_notes_with_hits_are_kept() {
    let query = Query {
        word: "ab".to_owned(),
        ..Query::default()
    };
    let mut search = Search::of(&query);
    search.add_note(0, &[], note(&["none"]));
    search.add_note(1, &[area(1.0, 1.0)], note(&["xa", "b ab"]));
    assert_eq!(search.found.notes, [note(&["xa", "b ab"])]);
    let ranges = search.found.hits.iter().map(|hit| {
        let place = hit.in_note.clone().unwrap();
        (hit.page, hit.areas.len(), place.note, place.letters)
    });
    assert_eq!(ranges.collect::<Vec<_>>(), [(1, 1, 0, 1..3), (1, 1, 0, 4..6)]);
}

#[test]
fn a_word_too_long_to_search_for_finds_nothing() {
    let query = Query {
        word: "a".repeat(5000),
        ..Query::default()
    };
    let search = Search::of(&query);
    assert!(search.is_over() && search.ranges(&Letters::of(&"a".repeat(6000))).is_empty());
}
