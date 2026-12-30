// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used)]
use office_core::search::Query;
use office_core::Limits;
use office_engine::{view_of, Found, View};
use std::path::Path;
use stop::testing::{points, points_when_closed_at};

fn view(name: &str) -> View {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/documents");
    let bytes = std::fs::read(folder.join(name)).unwrap();
    view_of(name, &bytes, Limits::for_memory(0)).unwrap()
}

fn query(word: &str) -> Query {
    Query {
        word: word.to_owned(),
        ..Query::default()
    }
}

fn places(found: &Found) -> Vec<(usize, bool)> {
    let hits = found.hits.iter();
    hits.map(|hit| (hit.page, hit.in_note.is_some())).collect()
}

#[test]
fn slides_are_searched_one_by_one_each_with_its_notes() {
    let view = view("notes.pptx");
    assert_eq!(
        places(&view.search(&query("april"))),
        [(1, false), (1, true), (4, false)]
    );
    let larch = view.search(&query("larch"));
    assert!(larch.hits.iter().all(|hit| hit.in_note.is_some()));
    assert_eq!(larch.notes.len(), 2);
}

#[test]
fn a_word_on_a_slide_is_marked_where_it_is_drawn() {
    let view = view("notes.pptx");
    let area = |word: &str| view.search(&query(word)).hits[0].areas[0].clone();
    let (first, both, second) = (area("spring"), area("spring meeting"), area("meeting"));
    assert_eq!((first.x, first.y), (both.x, both.y));
    assert!((both.right() - second.right()).abs() < 0.01);
    assert!(first.right() < second.x && second.right() < view.page_size(0).0);
}

#[test]
fn a_search_nobody_waits_for_ends() {
    for (name, word) in [("letter.docx", "the"), ("budget.xlsx", "1"), ("notes.pptx", "e")] {
        let view = view(name);
        let all = points(|| drop(view.search(&query(word))));
        assert!(all > 8, "{name} {all}");
        let reached = points_when_closed_at(all / 2, || view.search(&query(word)));
        assert!(reached <= all / 2 + 1, "{name} {reached} of {all}");
    }
}
