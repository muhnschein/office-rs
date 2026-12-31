// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use crate::keeping::Keeper;
use crate::region::Locale;
use crate::session::{Failure, Refusal, Session};
use std::cell::RefCell;
use std::sync::mpsc::channel;

const BUDGET: &[u8] = include_bytes!("../../../../tests/documents/budget.xlsx");

fn session() -> Session {
    let limits = Limits::for_memory(0);
    Session::from_bytes("budget.xlsx", BUDGET, limits, &Locale::default()).unwrap()
}

fn typed(cell: &str, input: &str) -> Change {
    Change::Cell {
        page: 0,
        cell: cell.to_owned(),
        input: input.to_owned(),
    }
}

fn shown(session: &mut Session) -> Hint {
    Hint::News(News::Shown(Arc::new(session.view().unwrap())))
}

fn result(number: u64, input: &str) -> Hint {
    let question = Question {
        page: 0,
        cell: "Z9".to_owned(),
        input: input.to_owned(),
    };
    Hint::Ask(number, question)
}

fn told(hints: Vec<Hint>) -> Vec<News> {
    told_with(|| 0, hints)
}

fn told_with(heap_used: fn() -> u64, hints: Vec<Hint>) -> Vec<News> {
    let (send, heard) = channel();
    let told = RefCell::new(Vec::new());
    for hint in hints {
        send.send(hint).unwrap();
    }
    drop(send);
    draw(
        Limits::for_memory(0),
        heap_used,
        Keeper::default(),
        &heard,
        &|news| {
            told.borrow_mut().push(news);
        },
    );
    told.into_inner()
}

fn views(news: &[News]) -> Vec<&View> {
    news.iter()
        .filter_map(|news| match news {
            News::Shown(view) => Some(view.as_ref()),
            _ => None,
        })
        .collect()
}

fn text(view: &View, cell: &str) -> String {
    let area = view.block(0, cell, cell).unwrap().area;
    let middle = (area.x + area.width / 2.0, area.y + area.height / 2.0);
    view.place(0, middle, middle).unwrap().text
}

#[test]
fn a_typed_value_shows_without_waiting_for_the_document() {
    let mut session = session();
    let news = told(vec![
        shown(&mut session),
        Hint::Step(1, typed("H3", "41")),
        Hint::Step(2, typed("H4", "=H3+1")),
    ]);
    let views = views(&news);
    let seen: Vec<_> = views.iter().map(|view| (view.revision, view.last_step)).collect();
    assert_eq!(seen, [(1, 0), (2, 1), (3, 2)]);
    assert_eq!([text(views[2], "H3"), text(views[2], "H4")], ["41", "42"]);
    assert!(views[2].can_undo && !views[2].can_redo);
    assert_eq!(
        views.iter().map(|view| view.unsaved).collect::<Vec<_>>(),
        [false, true, true]
    );
}

#[test]
fn a_view_of_the_document_keeps_what_was_typed_since() {
    let mut session = session();
    let start = shown(&mut session);
    session.step(1, &typed("H3", "41")).unwrap();
    let news = told(vec![
        start,
        Hint::Step(1, typed("H3", "41")),
        Hint::Step(2, typed("H4", "7")),
        shown(&mut session),
    ]);
    let last = *views(&news).last().unwrap();
    assert_eq!((last.revision, last.last_step), (4, 2));
    assert_eq!([text(last, "H3"), text(last, "H4")], ["41", "7"]);
}

#[test]
fn the_document_has_the_last_word() {
    let mut session = session();
    let start = shown(&mut session);
    session.step(1, &typed("H3", "40")).unwrap();
    let news = told(vec![start, Hint::Step(1, typed("H3", "41")), shown(&mut session)]);
    let last = *views(&news).last().unwrap();
    assert_eq!((last.revision, last.last_step), (3, 1));
    assert_eq!((text(last, "H3").as_str(), last.unsaved), ("40", true));
}

#[test]
fn an_undo_waits_for_the_document() {
    let mut session = session();
    let start = shown(&mut session);
    session.step(1, &typed("H3", "41")).unwrap();
    let typed_in = shown(&mut session);
    let before = vec![
        start,
        Hint::Step(1, typed("H3", "41")),
        Hint::Step(2, Change::Undo),
        typed_in,
    ];
    session.step(2, &Change::Undo).unwrap();
    let news = told(before.into_iter().chain([shown(&mut session)]).collect());
    let seen: Vec<_> = views(&news).iter().map(|view| view.last_step).collect();
    assert_eq!(seen, [0, 1, 1, 2]);
    let last = *views(&news).last().unwrap();
    assert_eq!(text(last, "H3"), "");
    assert!(!last.can_undo && last.can_redo);
}

#[test]
fn an_unchanged_page_keeps_its_revision() {
    let mut session = session();
    let start = [shown(&mut session), shown(&mut session)];
    session.step(1, &typed("H3", "41")).unwrap();
    let changed = [shown(&mut session), shown(&mut session)];
    let news = told(start.into_iter().chain(changed).collect());
    let seen: Vec<_> = views(&news).iter().map(|view| view.revision).collect();
    assert_eq!(seen, [1, 1, 2, 2]);
}

#[test]
fn other_news_passes_in_order() {
    let mut session = session();
    let answered = Hint::News(News::Answered(1, Err(Refusal("no".to_owned()))));
    let news = told(vec![
        answered,
        shown(&mut session),
        Hint::News(News::Failed(Failure::Damaged)),
    ]);
    assert!(matches!(&news[0], News::Answered(1, Err(Refusal(reason))) if reason == "no"));
    assert!(matches!(&news[1], News::Shown(_)));
    assert!(matches!(&news[2], News::Failed(Failure::Damaged)));
    assert_eq!(news.len(), 3);
}

#[test]
fn only_the_newest_input_is_worked_out() {
    let mut session = session();
    let news = told(vec![
        shown(&mut session),
        result(1, "=1+1"),
        Hint::Step(1, typed("H3", "41")),
        result(3, "=2+3"),
    ]);
    let answers: Vec<_> = news
        .iter()
        .filter_map(|news| match news {
            News::Told(number, answer) => Some((*number, answer.clone().unwrap())),
            _ => None,
        })
        .collect();
    assert_eq!(answers, [(3, "5".to_owned())]);
    assert_eq!(views(&news).len(), 2);
}

fn desk<T: Fn(News)>(heap_used: fn() -> u64, tell: &T) -> Desk<'_, T> {
    let limits = Limits::for_memory(0);
    Desk {
        sketch: Sketch::new(limits.cell_characters),
        limits,
        heap_used,
        keeper: Keeper::default(),
        shown: None,
        revision: 0,
        stamp: None,
        note: None,
        fixed: false,
        tell,
    }
}

#[test]
fn a_sketched_view_keeps_what_the_document_said_about_its_file() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/documents/budget.xlsx");
    let stamp = Some(Stamp::of(&std::fs::metadata(path).unwrap()));
    let real = View {
        stamp,
        note: Some(Note::PartsMissing),
        fixed: true,
        ..session().view().unwrap()
    };
    let news = told(vec![
        Hint::News(News::Shown(Arc::new(real))),
        Hint::Step(1, typed("H3", "41")),
    ]);
    let views = views(&news);
    assert_eq!(views.len(), 2);
    for view in views {
        assert_eq!(
            (view.stamp, view.note, view.fixed),
            (stamp, Some(Note::PartsMissing), true)
        );
    }
}

#[test]
fn a_failure_in_the_sketch_leaves_the_document_shown() {
    let mut session = session();
    let told = RefCell::new(Vec::new());
    let tell = |news| told.borrow_mut().push(news);
    let mut desk = desk(|| 0, &tell);
    desk.take(shown(&mut session));
    assert_eq!(desk.guarded(|_| -> Option<()> { panic!("sketch") }), None);
    desk.take(Hint::Step(1, typed("H3", "41")));
    session.step(1, &typed("H3", "41")).unwrap();
    desk.take(shown(&mut session));
    let news = told.borrow();
    let last = *views(&news).last().unwrap();
    assert_eq!((views(&news).len(), last.last_step), (2, 1));
    assert_eq!(text(last, "H3"), "41");
}

#[test]
fn without_memory_to_spare_only_the_document_is_shown() {
    let mut session = session();
    let news = told_with(
        || Limits::for_memory(0).heap_bytes / 2,
        vec![
            shown(&mut session),
            Hint::Step(1, typed("H3", "41")),
            result(1, "=1+1"),
        ],
    );
    assert_eq!(views(&news).len(), 1);
    assert!(matches!(news.last().unwrap(), News::Told(1, None)));
}

#[test]
fn a_sketch_that_lost_its_book_for_a_while_gives_no_wrong_answers_and_forgets_no_step() {
    let mut session = session();
    let told = RefCell::new(Vec::new());
    let tell = |news| told.borrow_mut().push(news);
    let mut desk = desk(|| 0, &tell);
    desk.take(shown(&mut session));
    desk.take(Hint::Step(1, typed("H3", "41")));
    desk.heap_used = || u64::MAX;
    desk.take(Hint::Step(2, typed("H4", "42")));
    desk.take(shown(&mut session));
    assert_eq!(views(&told.borrow()).last().unwrap().last_step, 0);
    desk.take(result(1, "=B3*2"));
    desk.heap_used = || 0;
    desk.take(result(2, "=B3*2"));
    desk.take(Hint::Step(3, typed("H5", "43")));
    session.step(1, &typed("H3", "41")).unwrap();
    desk.take(shown(&mut session));
    desk.take(result(3, "=B3*2"));
    let news = told.borrow();
    let answers: Vec<_> = news
        .iter()
        .filter_map(|news| match news {
            News::Told(number, answer) => Some((*number, answer.as_deref())),
            _ => None,
        })
        .collect();
    assert_eq!(answers, [(1, None), (2, None), (3, Some("1640"))]);
    let last = *views(&news).last().unwrap();
    assert_eq!(last.last_step, 3);
    assert_eq!(
        ["H3", "H4", "H5"].map(|cell| text(last, cell)),
        ["41", "42", "43"]
    );
}
