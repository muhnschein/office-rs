// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic, clippy::arithmetic_side_effects)]
use office_core::drawing::Stamp;
use office_core::tiles::Tile;
use office_core::typing::Edit;
use office_core::Limits;
use office_engine::{
    view_of, Accepted, Change, Drawn, Engine, Job, Locale, News, Painter, Raster, Request, TextStep, View,
};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use stop::testing::{at_point, passed, points, points_when_closed_at};
use wordcraft_engine::doc::Document;

const HANG: Duration = Duration::from_mins(2);
const CORNER: Tile = Tile { column: 0, row: 0 };
const BELOW: Tile = Tile { column: 0, row: 1 };
const PLACES_TO_STOP: u64 = 12;
const LEAST_PER_PICTURE: u64 = 3;

const CLOSED_AT: u64 = 40;
const POINTS_AFTER_CLOSING: u64 = 3;

static OPENING: Gate = Gate::new();
static DRAWING: Gate = Gate::new();

struct Gate(OnceLock<(Sender<()>, Mutex<Receiver<()>>)>);

impl Gate {
    const fn new() -> Self {
        Self(OnceLock::new())
    }

    fn set_up(&self) -> (Receiver<()>, Sender<()>) {
        let (reached, wait) = channel();
        let (go_on, held) = channel();
        self.0.set((reached, Mutex::new(held))).unwrap();
        (wait, go_on)
    }

    fn hold_in_the_middle(&'static self) {
        at_point(CLOSED_AT, || {
            let (reached, held) = self.0.get().unwrap();
            reached.send(()).unwrap();
            held.lock().unwrap().recv_timeout(HANG).unwrap();
        });
    }
}

struct AtTheEnd(Sender<u64>);

impl Drop for AtTheEnd {
    fn drop(&mut self) {
        self.0.send(passed()).unwrap_or_default();
    }
}

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/documents")
        .join(name)
}

fn request(path: PathBuf, on_start: fn()) -> Request {
    Request {
        path,
        width: 400.0,
        limits: Limits::for_memory(0),
        on_start,
        heap_used: || 0,
        drafting: None,
        heap_taken_here: || 0,
        locale: Locale::default(),
    }
}

fn word(step: u64, text: &str) -> Job {
    let edit = Edit::Replace {
        back: 0,
        ahead: 0,
        text: text.to_owned(),
        composed: 0,
    };
    Job::Step(step, Change::Text(TextStep::Edit(edit)))
}

fn change(step: u64, cell: &str) -> Job {
    let change = Change::Cell {
        page: 0,
        cell: cell.to_owned(),
        input: "1000".to_owned(),
    };
    Job::Step(step, change)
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
    assert!(all > PLACES_TO_STOP * (POINTS_AFTER_CLOSING + 1), "{all}");
    for place in 0..PLACES_TO_STOP {
        let at = 1 + place * all / PLACES_TO_STOP;
        let reached = points_when_closed_at(at, || drawn(name, bytes));
        assert!(
            (at..=at + POINTS_AFTER_CLOSING).contains(&reached),
            "{reached}, closed at {at} of {all}"
        );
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
fn an_odt_stops_anywhere_and_leaves_no_trace() {
    let bytes = include_bytes!("../../../tests/documents/notes.odt");
    stops_anywhere_and_leaves_no_trace("notes.odt", bytes);
}

#[test]
fn an_ods_stops_anywhere_and_leaves_no_trace() {
    let bytes = include_bytes!("../../../tests/documents/budget.ods");
    stops_anywhere_and_leaves_no_trace("budget.ods", bytes);
}

#[test]
fn a_csv_can_stop_at_every_row_it_reads_and_every_cell_it_measures() {
    let list = |rows: usize| "clover,willow\n".repeat(rows);
    let opening = |rows: usize| {
        let list = list(rows);
        points(|| drop(view_of("a.csv", list.as_bytes(), Limits::for_memory(0)).unwrap()))
    };
    let (rows, cells) = (200, 2 * 200);
    let (read, measured, recalculated) = (rows, cells, cells);
    assert!(opening(300) - opening(100) >= read + measured + recalculated);
    stops_anywhere_and_leaves_no_trace("a.csv", list(300).as_bytes());
}

#[test]
fn slides_stop_anywhere_and_leave_no_trace() {
    let bytes = include_bytes!("../../../tests/documents/talk.pptx");
    stops_anywhere_and_leaves_no_trace("talk.pptx", bytes);
}

#[test]
fn a_document_closed_while_it_opens_ends_there_and_is_never_shown() {
    let (reached, go_on) = OPENING.set_up();
    let (tell, news) = channel();
    let (tell_points, points) = channel();
    let end = AtTheEnd(tell_points);
    let tell = move |event| {
        let _kept_until_the_thread_ends = &end;
        tell.send(event).unwrap();
    };
    let engine = Engine::open(
        request(sample("letter.docx"), || OPENING.hold_in_the_middle()),
        tell,
    )
    .unwrap();
    reached.recv_timeout(HANG).unwrap();
    drop(engine);
    go_on.send(()).unwrap();
    assert!(ended(&news));
    assert_eq!(points.recv_timeout(HANG), Ok(CLOSED_AT));
}

fn told_after_closing(path: PathBuf, jobs: Vec<Job>) -> Receiver<News> {
    let (tell, news) = channel();
    let (go_on, held) = channel::<()>();
    let tell = move |event: News| {
        let first = matches!(&event, News::Answered(1, _));
        tell.send(event).unwrap();
        if first {
            held.recv().unwrap();
        }
    };
    let engine = Engine::open(request(path, || {}), tell).unwrap();
    assert!(matches!(news.recv_timeout(HANG), Ok(News::Shown(_))));
    assert!(engine.send(word(1, "kilo")));
    assert!(matches!(news.recv_timeout(HANG), Ok(News::Shown(_))));
    assert!(matches!(news.recv_timeout(HANG), Ok(News::Answered(1, Ok(())))));
    for job in jobs {
        assert!(engine.send(job));
    }
    drop(engine);
    go_on.send(()).unwrap();
    news
}

#[test]
fn closing_finishes_a_save_with_what_came_before_it_and_nothing_after() {
    let save = || Job::Save(Accepted::default());
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("letter.docx");
    for jobs in [
        vec![word(2, "lima"), save()],
        vec![word(2, "lima"), save(), word(3, "mike")],
    ] {
        std::fs::copy(sample("letter.docx"), &path).unwrap();
        let news = told_after_closing(path.clone(), jobs);
        assert!(matches!(news.recv_timeout(HANG), Ok(News::Shown(_))));
        assert!(matches!(news.recv_timeout(HANG), Ok(News::Answered(2, Ok(())))));
        assert!(matches!(news.recv_timeout(HANG), Ok(News::Shown(_))));
        assert!(matches!(news.recv_timeout(HANG), Ok(News::Saved(Ok(())))));
        assert!(ended(&news));
        let mut file = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut saved = String::new();
        file.by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut saved)
            .unwrap();
        assert!(saved.contains("kilolima") && !saved.contains("mike"));
    }
}

#[test]
fn closing_without_a_save_drops_the_changes_still_waiting() {
    let news = told_after_closing(sample("letter.docx"), vec![word(2, "lima")]);
    assert!(ended(&news));
}

#[test]
fn closing_a_sheet_finishes_its_save_and_ends_both_of_its_threads() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("budget.xlsx");
    std::fs::copy(sample("budget.xlsx"), &path).unwrap();
    let (tell, news) = channel();
    let engine = Engine::open(request(path.clone(), || {}), move |event| {
        tell.send(event).unwrap();
    })
    .unwrap();
    assert!(engine.send(change(1, "B3")));
    assert!(engine.send(Job::Save(Accepted::default())));
    drop(engine);
    let told: Vec<News> = std::iter::from_fn(|| news.recv_timeout(HANG).ok()).collect();
    assert!(matches!(told.last(), Some(News::Saved(Ok(())))));
    assert!(ended(&news));
    let saved = std::fs::read(&path).unwrap();
    let again = view_of("budget.xlsx", &saved, Limits::for_memory(0)).unwrap();
    assert_eq!(input_of(&again, "B3"), "1000");
}

fn input_of(view: &View, cell: &str) -> String {
    let (width, height) = view.page_size(0);
    let middle = |lines: Vec<office_engine::Line>, name: &str| {
        let line = lines.into_iter().find(|line| line.name == name).unwrap();
        line.start + line.size / 2.0
    };
    let (column, row) = cell.split_at(1);
    let x = middle(view.columns(0, 0.0, width), column);
    let y = middle(view.rows(0, 0.0, height), row);
    view.place(0, (x, y), (x, y)).unwrap().input
}

#[test]
fn a_tile_of_a_closed_page_gives_way_to_the_next_document() {
    let (reached, go_on) = DRAWING.set_up();
    let long = Document::from_text(&"kilo lima mike ".repeat(200));
    let long = wordcraft_engine::io::save_bytes("long.docx", &long).unwrap();
    let slow = Arc::new(view_of("long.docx", &long, Limits::for_memory(0)).unwrap());
    let quick = include_bytes!("../../../tests/documents/budget.xlsx");
    let quick = Arc::new(view_of("budget.xlsx", quick, Limits::for_memory(0)).unwrap());
    let of_slow = points(|| drop(slow.paint(0, 2.0, CORNER)));
    let of_quick = points(|| drop(quick.paint(0, 2.0, CORNER)));
    assert!(of_slow > CLOSED_AT + 2 * POINTS_AFTER_CLOSING, "{of_slow}");
    let (tell, drawn) = channel();
    let tell = move |tile: Drawn| tell.send((tile.viewer, passed())).unwrap_or_default();
    let painter = Painter::start(1, || DRAWING.hold_in_the_middle(), tell).unwrap();
    let stamp = Stamp {
        revision: 1,
        page: 0,
        zoom: 2.0,
    };
    painter.wish(1, stamp, slow, vec![CORNER, BELOW]);
    reached.recv_timeout(HANG).unwrap();
    painter.forget(1);
    painter.wish(2, stamp, quick, vec![CORNER]);
    go_on.send(()).unwrap();
    let (viewer, points) = drawn.recv_timeout(HANG).unwrap();
    assert_eq!(viewer, 2);
    assert!(points <= CLOSED_AT + of_quick + POINTS_AFTER_CLOSING, "{points}");
}
