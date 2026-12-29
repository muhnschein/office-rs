// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic)]
use office_core::drawing::Stamp;
use office_core::tiles::Tile;
use office_core::Limits;
use office_engine::{view_of, Change, Engine, Job, News, Painter, Raster, Request, View};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;
use stop::testing::{end_at, points};
use wordcraft_engine::doc::Document;

const HANG: Duration = Duration::from_secs(120);
const CORNER: Tile = Tile { column: 0, row: 0 };
const BELOW: Tile = Tile { column: 0, row: 1 };
const PLACES_TO_STOP: u64 = 12;
const LEAST_PER_PICTURE: u64 = 3;

static CLOSED: Barrier = Barrier::new(2);

fn request(name: &str, on_start: fn()) -> Request {
    Request {
        path: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/documents")
            .join(name),
        width: 400.0,
        limits: Limits::for_memory(0),
        on_start,
    }
}

fn change(cell: &str) -> Change {
    Change::Cell {
        page: 0,
        cell: cell.to_owned(),
        input: "1000".to_owned(),
    }
}

fn painted(view: &View) -> [Raster; 2] {
    [CORNER, BELOW].map(|tile| view.paint(0, 2.0, tile))
}

fn drawn(name: &str, bytes: &[u8]) -> Option<[Raster; 2]> {
    let view = view_of(name, bytes, Limits::for_memory(0)).ok()?;
    Some(painted(&view))
}

fn ended(news: &Receiver<News>) -> bool {
    matches!(news.recv_timeout(HANG), Err(RecvTimeoutError::Disconnected))
}

fn stops_anywhere_and_leaves_no_trace(name: &str, bytes: &[u8]) {
    let view = view_of(name, bytes, Limits::for_memory(0)).unwrap();
    let whole = Some(painted(&view));
    let painting = points(|| drop(painted(&view)));
    let all = points(|| drop(drawn(name, bytes)));
    assert!(painting >= 2 * LEAST_PER_PICTURE, "{painting}");
    assert!(all > painting + PLACES_TO_STOP, "{painting} of {all}");
    for place in 0..=PLACES_TO_STOP {
        let at = 1 + place * (all - 1) / PLACES_TO_STOP;
        assert!(end_at(at, || drawn(name, bytes)).is_none(), "{at} of {all}");
        assert!(drawn(name, bytes) == whole, "after {at} of {all}");
    }
}

#[test]
fn a_letter_stops_anywhere_and_leaves_no_trace() {
    let bytes = include_bytes!("../../../tests/documents/letter.docx");
    stops_anywhere_and_leaves_no_trace("letter.docx", bytes);
}

#[test]
fn text_with_objects_stops_anywhere_and_leaves_no_trace() {
    let bytes = include_bytes!("../../../tests/documents/objects.docx");
    stops_anywhere_and_leaves_no_trace("objects.docx", bytes);
}

#[test]
fn a_workbook_stops_anywhere_and_leaves_no_trace() {
    let bytes = include_bytes!("../../../tests/documents/budget.xlsx");
    stops_anywhere_and_leaves_no_trace("budget.xlsx", bytes);
}

#[test]
fn slides_stop_anywhere_and_leave_no_trace() {
    let bytes = include_bytes!("../../../tests/documents/talk.pptx");
    stops_anywhere_and_leaves_no_trace("talk.pptx", bytes);
}

#[test]
fn a_document_closed_while_it_opens_is_never_shown() {
    let (tell, news) = channel();
    let wait_until_closed = || drop(CLOSED.wait());
    let request = request("letter.docx", wait_until_closed);
    let engine = Engine::open(request, move |event| tell.send(event).unwrap()).unwrap();
    drop(engine);
    CLOSED.wait();
    assert!(ended(&news));
}

fn told_after_closing(jobs: Vec<Job>) -> Receiver<News> {
    let (tell, news) = channel();
    let (go_on, held) = channel::<()>();
    let tell = move |event: News| {
        let first = matches!(&event, News::Changed(told, _) if *told == change("B3"));
        tell.send(event).unwrap();
        if first {
            held.recv().unwrap();
        }
    };
    let engine = Engine::open(request("budget.xlsx", || {}), tell).unwrap();
    assert!(matches!(news.recv_timeout(HANG), Ok(News::Shown(_))));
    engine.send(Job::Change(change("B3")));
    assert!(matches!(news.recv_timeout(HANG), Ok(News::Changed(..))));
    for job in jobs {
        assert!(engine.send(job));
    }
    drop(engine);
    go_on.send(()).unwrap();
    news
}

#[test]
fn closing_finishes_a_save_with_what_came_before_it_and_nothing_after() {
    let b4 = || Job::Change(change("B4"));
    let b5 = || Job::Change(change("B5"));
    for jobs in [vec![b4(), Job::Save], vec![b4(), Job::Save, b5()]] {
        let news = told_after_closing(jobs);
        assert!(matches!(news.recv_timeout(HANG), Ok(News::Shown(_))));
        assert!(matches!(news.recv_timeout(HANG), Ok(News::Changed(told, Ok(()))) if told == change("B4")));
        let Ok(News::Saved(Ok(saved))) = news.recv_timeout(HANG) else {
            panic!("expected the saved document");
        };
        assert!(ended(&news));
        let again = view_of("budget.xlsx", &saved.written, Limits::for_memory(0)).unwrap();
        assert_eq!(input_of(&again, "B3"), "1000");
        assert_eq!(input_of(&again, "B4"), "1000");
        assert_ne!(input_of(&again, "B5"), "1000");
    }
}

#[test]
fn closing_without_a_save_drops_the_changes_still_waiting() {
    assert!(ended(&told_after_closing(vec![Job::Change(change("B4"))])));
}

fn input_of(view: &View, cell: &str) -> String {
    let (width, height) = view.page_size(0);
    let middle = |lines: Vec<office_engine::Line>, name: &str| {
        let line = lines.into_iter().find(|line| line.name == name).unwrap();
        line.start + line.size / 2.0
    };
    let x = middle(view.columns(0, 0.0, width), &cell[..1]);
    let y = middle(view.rows(0, 0.0, height), &cell[1..]);
    view.place(0, (x, y), (x, y)).unwrap().input
}

#[test]
fn a_tile_of_a_closed_page_gives_way_to_the_next_document() {
    let endless = Document::from_text(&"kilo lima mike ".repeat(20_000));
    let endless = wordcraft_engine::io::save_bytes("endless.docx", &endless).unwrap();
    let slow = Arc::new(view_of("endless.docx", &endless, Limits::for_memory(0)).unwrap());
    let quick = include_bytes!("../../../tests/documents/budget.xlsx");
    let quick = Arc::new(view_of("budget.xlsx", quick, Limits::for_memory(0)).unwrap());
    let (tell, drawn) = channel();
    let painter = Painter::start(1, || {}, move |tile| tell.send(tile).unwrap_or_default()).unwrap();
    let stamp = Stamp {
        revision: 1,
        page: 0,
        zoom: 2.0,
    };
    painter.wish(1, stamp, Arc::clone(&slow), vec![CORNER, BELOW]);
    while Arc::strong_count(&slow) < 3 {
        thread::yield_now();
    }
    painter.forget(1);
    painter.wish(2, stamp, quick, vec![CORNER]);
    assert_eq!(drawn.recv_timeout(HANG).unwrap().viewer, 2);
}
