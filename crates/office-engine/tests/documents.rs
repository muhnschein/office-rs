// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic)]
use deckcraft_engine::model::ShapeKind;
use office_core::recent::Spot;
use office_core::tiles::{Tile, TILE};
use office_core::Limits;
use office_engine::{
    resave, view_of, Change, Engine, Failure, Job, Locale, News, Place, Question, Refusal, Request, TextStep,
    View, PICTURE,
};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const HANG: Duration = Duration::from_secs(120);
const WHITE: [u8; 4] = [255; 4];

struct Desk {
    engine: Engine,
    news: Receiver<News>,
}

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/documents")
        .join(name)
}

fn request(path: PathBuf) -> Request {
    Request {
        path,
        width: 400.0,
        limits: Limits::for_memory(0),
        on_start: || {},
        heap_used: || 0,
        heap_taken_here: || 0,
        locale: Locale::default(),
    }
}

impl Desk {
    fn open(path: PathBuf) -> Desk {
        let (tell, news) = channel();
        let engine = Engine::open(request(path), move |event| tell.send(event).unwrap_or_default()).unwrap();
        Desk { engine, news }
    }

    fn next(&self) -> News {
        self.news.recv_timeout(HANG).unwrap()
    }

    fn view(&self) -> Arc<View> {
        match self.next() {
            News::Shown(view) => view,
            News::Failed(failure) => panic!("{failure:?}"),
            News::Answered(..) | News::Told(..) | News::Copied(..) | News::Saved(_) | News::Counted(_) => {
                panic!("expected a view")
            }
        }
    }

    fn step(&self, number: u64, change: Change) -> (Arc<View>, Result<(), Refusal>) {
        assert!(self.engine.send(Job::Step(number, change)));
        let mut view = self.view();
        loop {
            assert_eq!(view.last_step, number);
            match self.next() {
                News::Shown(newer) => view = newer,
                News::Answered(told, answer) if told == number => return (view, answer),
                _ => panic!("expected the answer to the step"),
            }
        }
    }

    fn change(&self, page: usize, cell: &str, input: &str) -> (Arc<View>, Result<(), Refusal>) {
        let change = Change::Cell {
            page,
            cell: cell.to_owned(),
            input: input.to_owned(),
        };
        self.step(1, change)
    }
}

fn failure(path: PathBuf) -> Failure {
    match Desk::open(path).next() {
        News::Failed(failure) => failure,
        _ => panic!("expected a failure"),
    }
}

fn failure_of_bytes(name: &str, bytes: &[u8]) -> Failure {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    failure(path)
}

fn cell(view: &View, page: usize, name: &str) -> Place {
    let (width, height) = view.page_size(page);
    let letters = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let find = |lines: Vec<office_engine::Line>, name: &str| {
        let line = lines.into_iter().find(|line| line.name == name).unwrap();
        line.start + line.size / 2.0
    };
    let x = find(view.columns(page, 0.0, width), letters);
    let y = find(view.rows(page, 0.0, height), &name[letters.len()..]);
    view.place(page, (x, y), (x, y)).unwrap()
}

fn colour_at(view: &View, page: usize, zoom: f64, x: f64, y: f64) -> [u8; 4] {
    let (x, y) = ((x * zoom) as u32, (y * zoom) as u32);
    let tile = Tile {
        column: x / TILE,
        row: y / TILE,
    };
    let raster = view.paint(page, zoom, tile);
    raster.pixel(x % TILE, y % TILE).unwrap()
}

fn inked(view: &View, page: usize, zoom: f64, tile: Tile) -> usize {
    let raster = view.paint(page, zoom, tile);
    raster
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| **pixel != WHITE)
        .count()
}

#[test]
fn a_letter_becomes_one_page_as_wide_as_asked() {
    let desk = Desk::open(sample("letter.docx"));
    let wide = desk.view();
    assert_eq!(
        (wide.page_count(), wide.first_page(), wide.page_name(0)),
        (1, 0, "")
    );
    assert_eq!(wide.page_size(0).0, 400.0);
    assert!(wide.columns(0, 0.0, 400.0).is_empty() && wide.rows(0, 0.0, 400.0).is_empty());
    for width in [500.0, 250.0] {
        assert!(desk.engine.send(Job::Width(width)));
    }
    let mut narrow = desk.view();
    while narrow.page_size(0).0 != 250.0 {
        narrow = desk.view();
    }
    assert!(narrow.revision > wide.revision);
    assert!(narrow.page_size(0).1 > wide.page_size(0).1);
    assert_eq!(wide.page_size(0).0, 400.0);
}

#[test]
fn an_unusable_or_equal_width_changes_nothing() {
    let desk = Desk::open(sample("letter.docx"));
    let shown = desk.view();
    for width in [400.0, 0.0, -5.0, f64::NAN] {
        assert!(desk.engine.send(Job::Width(width)));
        let (after, _) = desk.step(1, Change::Undo);
        assert_eq!(after.revision, shown.revision, "{width}");
    }
}

#[test]
fn a_word_under_the_finger_is_found_and_grows_to_a_passage() {
    let desk = Desk::open(sample("letter.docx"));
    let view = desk.view();
    let title = view.place(0, (40.0, 40.0), (40.0, 40.0)).unwrap();
    assert_eq!(title.text, "The");
    let word = &title.areas[0];
    assert!(word.x < 40.0 && 40.0 < word.right() && word.y < 40.0 && 40.0 < word.bottom());
    let below = (60.0, 200.0);
    let passage = view.place(0, (40.0, 40.0), below).unwrap();
    assert!(
        passage
            .text
            .starts_with("The allotment in spring\nBeds are dug over in March"),
        "{}",
        passage.text
    );
    assert!(passage.areas.len() > 3);
    assert!(!title.turned && !passage.turned);
    let upwards = view.place(0, below, (40.0, 40.0)).unwrap();
    assert!(upwards.turned);
    assert_eq!((upwards.text, upwards.areas), (passage.text, passage.areas));
    assert_eq!(view.place(7, (40.0, 40.0), (40.0, 40.0)), None);
}

#[test]
fn a_workbook_lists_its_visible_sheets() {
    let desk = Desk::open(sample("budget.xlsx"));
    let view = desk.view();
    assert_eq!((view.page_count(), view.first_page()), (2, 0));
    assert_eq!(
        (view.page_name(0), view.page_name(1), view.page_name(2)),
        ("Budget", "Rows", "")
    );
    let title = cell(&view, 0, "C1");
    assert_eq!(
        (title.name.as_str(), title.text.as_str()),
        ("A1", "Household budget")
    );
    let columns = view.columns(0, 0.0, title.areas[0].width - 1.0);
    let names: Vec<&str> = columns.iter().map(|line| line.name.as_str()).collect();
    assert_eq!(names, ["A", "B", "C", "D"]);
    assert_eq!(columns[1].start, columns[0].size);
    let last = view.rows(1, 0.0, f64::MAX).pop().unwrap();
    assert_eq!(last.start + last.size, view.page_size(1).1);
    assert!(last.name.parse::<u32>().unwrap() > 501, "{}", last.name);
    assert_eq!(view.place(0, (0.0, 0.0), (-1.0, 5.0)), None);
    assert_eq!(view.place(0, (0.0, 0.0), (5.0, f64::MAX)), None);
}

#[test]
fn a_change_recalculates_into_a_new_view_and_leaves_the_old_one() {
    let desk = Desk::open(sample("budget.xlsx"));
    let before = desk.view();
    let total = cell(&before, 0, "D3");
    assert_eq!(
        (total.text.as_str(), total.input.as_str()),
        ("1,640.00 €", "=B3+C3")
    );
    let (after, answer) = desk.change(0, "B3", "1000");
    assert_eq!(answer, Ok(()));
    assert!(after.revision > before.revision);
    assert_eq!(cell(&after, 0, "D3").text, "1,820.00 €");
    assert_eq!(cell(&after, 0, "D8").text, "2,768.75 €");
    assert_eq!(cell(&before, 0, "D3").text, "1,640.00 €");
    assert_eq!(cell(&desk.change(1, "A2", "7").0, 1, "B2").text, "49");
}

#[test]
fn a_change_that_does_not_fit_is_refused_and_draws_nothing_new() {
    let desk = Desk::open(sample("budget.xlsx"));
    let before = desk.view();
    assert!(!before.fixed);
    let (after, answer) = desk.change(0, "D3", "=SUM(");
    assert!(!answer.unwrap_err().0.is_empty());
    assert_eq!(after.revision, before.revision);
    assert!(!after.can_undo);
    assert!(desk.change(0, "no cell", "1").1.is_err());
    assert!(desk.change(9, "A1", "1").1.is_err());
    let letter = Desk::open(sample("letter.docx"));
    letter.view();
    assert_eq!(letter.change(0, "A1", "1").1, Err(Refusal::default()));
    for name in ["budget.ods", "budget.xls", "hives.csv"] {
        let desk = Desk::open(sample(name));
        assert!(desk.view().fixed, "{name}");
        let (after, answer) = desk.change(0, "A1", "1");
        assert_eq!(answer, Err(Refusal("other format".to_owned())), "{name}");
        assert!(after.fixed && !after.unsaved, "{name}");
        let sum = Question {
            page: 0,
            cell: "Z9".to_owned(),
            input: "=1+1".to_owned(),
        };
        assert!(!desk.engine.ask(1, sum), "{name}");
        let copy = Change::Area {
            page: 0,
            area: "A1".to_owned(),
            tool: "copy".to_owned(),
            value: String::new(),
        };
        assert!(desk.engine.send(Job::Step(2, copy)));
        let told: Vec<News> = (0..3).map(|_| desk.next()).collect();
        assert!(
            told.iter().any(|news| matches!(news, News::Copied(2, _))),
            "{name}"
        );
        assert!(
            told.iter().any(|news| matches!(news, News::Answered(2, Ok(())))),
            "{name}"
        );
    }
    let slides = Desk::open(sample("talk.pptx"));
    slides.view();
    assert!(slides.step(1, Change::Undo).1.is_err());
}

#[test]
fn a_changed_cell_can_be_undone_and_done_again() {
    let desk = Desk::open(sample("budget.xlsx"));
    let shown = desk.view();
    assert_eq!((shown.can_undo, shown.can_redo), (false, false));
    let total = |view: &View| (cell(view, 0, "D3").text, view.can_undo, view.can_redo);
    let new = || ("1,820.00 €".to_owned(), true, false);
    assert_eq!(total(&desk.change(0, "B3", "1000").0), new());
    let (undone, _) = desk.step(2, Change::Undo);
    assert_eq!(total(&undone), ("1,640.00 €".to_owned(), false, true));
    assert_eq!(total(&desk.step(3, Change::Redo).0), new());
    assert!(desk.step(4, Change::Redo).1.is_err());
}

#[test]
fn every_waiting_step_is_answered_in_order_after_a_view_that_has_it() {
    let refused = Err(Refusal::default());
    for (name, answer) in [("letter.docx", refused), ("budget.xlsx", Ok(()))] {
        answers_in_order(name, &answer);
    }
}

fn answers_in_order(name: &str, expected: &Result<(), Refusal>) {
    let desk = Desk::open(sample(name));
    desk.view();
    let set = |input: &str| Change::Cell {
        page: 0,
        cell: "B3".to_owned(),
        input: input.to_owned(),
    };
    for number in 1..=20 {
        assert!(desk.engine.send(Job::Step(number, set(&number.to_string()))));
    }
    let (mut shown, mut answered) = (0, 0);
    while answered < 20 {
        match desk.next() {
            News::Shown(view) => shown = view.last_step,
            News::Answered(number, answer) => {
                assert_eq!((number, answer), (answered + 1, expected.clone()));
                assert!(number <= shown, "answer {number} before the view with it");
                answered = number;
            }
            News::Failed(_) | News::Told(..) | News::Copied(..) | News::Saved(_) | News::Counted(_) => {
                panic!("expected views and answers")
            }
        }
    }
}

#[test]
fn a_sheet_answers_while_typing_and_other_documents_do_not() {
    let desk = Desk::open(sample("budget.xlsx"));
    desk.view();
    let typed = |input: &str| Question {
        page: 0,
        cell: "Z1".to_owned(),
        input: input.to_owned(),
    };
    assert!(desk.engine.ask(7, typed("=6*7")));
    assert!(matches!(desk.next(), News::Told(7, Some(result)) if result == "42"));
    assert!(desk.engine.ask(8, typed("=6*")));
    assert!(matches!(desk.next(), News::Told(8, None)));
    let letter = Desk::open(sample("letter.docx"));
    assert!(!letter.engine.ask(1, typed("=6*7")));
}

#[test]
fn a_typed_value_is_shown_before_the_document_has_it() {
    let desk = Desk::open(sample("budget.xlsx"));
    let start = desk.view();
    let typed = Change::Cell {
        page: 0,
        cell: "B3".to_owned(),
        input: "1000".to_owned(),
    };
    assert!(desk.engine.send(Job::Step(1, typed)));
    let (drawn, settled) = (desk.view(), desk.view());
    for (view, revision) in [(&drawn, start.revision + 1), (&settled, start.revision + 2)] {
        assert_eq!((view.revision, view.last_step), (revision, 1));
        assert_eq!(cell(view, 0, "B3").text, "1,000.00 €");
    }
    assert!(matches!(desk.next(), News::Answered(1, Ok(()))));
}

#[test]
fn a_document_that_failed_takes_no_more_jobs() {
    for name in ["locked.docx", "locked.xlsx"] {
        let desk = Desk::open(sample(name));
        assert!(matches!(desk.next(), News::Failed(Failure::Locked)), "{name}");
        let failed = Instant::now();
        while desk.engine.send(Job::Width(300.0)) {
            assert!(failed.elapsed() < HANG, "{name}");
            std::thread::yield_now();
        }
    }
}

#[test]
fn every_thread_is_prepared_before_it_works() {
    static PREPARED: Mutex<Vec<String>> = Mutex::new(Vec::new());
    for (name, threads) in [
        ("letter.docx", &["document"][..]),
        ("budget.xlsx", &["document", "sketch"]),
    ] {
        let on_start = || {
            let thread = std::thread::current();
            PREPARED.lock().unwrap().push(thread.name().unwrap().to_owned());
        };
        let (tell, news) = channel();
        let request = Request {
            on_start,
            ..request(sample(name))
        };
        let engine = Engine::open(request, move |event| tell.send(event).unwrap_or_default()).unwrap();
        assert!(matches!(news.recv_timeout(HANG), Ok(News::Shown(_))), "{name}");
        let mut prepared = std::mem::take(&mut *PREPARED.lock().unwrap());
        prepared.sort();
        assert_eq!(prepared, threads, "{name}");
        drop(engine);
    }
}

#[test]
fn an_unchanged_document_is_written_the_same_each_time() {
    for name in ["letter.docx", "budget.xlsx", "talk.pptx"] {
        let bytes = std::fs::read(sample(name)).unwrap();
        assert!(
            resave(name, &bytes).unwrap() == resave(name, &bytes).unwrap(),
            "{name}"
        );
    }
    assert_eq!(resave("letter.pdf", b"PDF"), Err(Failure::Unknown));
}

#[test]
fn a_sound_in_a_slide_is_kept_when_saving() {
    let bytes = include_bytes!("../../../tests/documents/sound.pptx");
    let sound = |bytes: &[u8]| {
        let (slides, _) = deckcraft_engine::cmd::file::open_checked("sound.pptx", bytes).unwrap();
        slides.slides[0]
            .shapes
            .iter()
            .find_map(|shape| match &shape.kind {
                ShapeKind::Media(sound) if !sound.video => {
                    slides.media(sound.media).map(|item| item.data.clone())
                }
                _ => None,
            })
    };
    let first = sound(bytes);
    assert!(first.as_ref().is_some_and(|data| data.starts_with(b"RIFF")));
    assert_eq!(sound(&resave("sound.pptx", bytes).unwrap()), first);
}

#[test]
fn slides_are_pages_of_one_size() {
    let desk = Desk::open(sample("talk.pptx"));
    let view = desk.view();
    assert_eq!(view.page_count(), 3);
    let (width, height) = view.page_size(0);
    assert!((width / height - 16.0 / 9.0).abs() < 0.001);
    assert_eq!(view.place(0, (9.0, 9.0), (9.0, 9.0)), None);
}

#[test]
fn a_slide_hands_over_its_notes_by_paragraph() {
    let view = Desk::open(sample("notes.pptx")).view();
    let notes = view.notes(1);
    assert_eq!(notes.len(), 8);
    assert!(notes[0].starts_with("The outer jetty is from 1998."));
    assert!(notes[1].starts_with("We lift the old deck in April,\nonce the ice is gone."));
    assert!(notes[4].contains("<b>one</b> open point & a reserve"));
    assert_eq!(view.notes(3), ["The larch is the largest item."]);
    assert!(view.has_notes(1) && view.has_notes(3));
    for without in [0, 4, 99] {
        assert!(!view.has_notes(without), "{without}");
        assert!(view.notes(without).is_empty(), "{without}");
    }
    assert!(Desk::open(sample("letter.docx")).view().notes(0).is_empty());
}

#[test]
fn a_hidden_slide_is_shown_only_when_asked_for() {
    let view = Desk::open(sample("notes.pptx")).view();
    assert_eq!(view.page_count(), 5);
    assert_eq!(view.show_from(0), [0, 1, 3, 4]);
    assert_eq!(view.show_from(2), [0, 1, 2, 3, 4]);
    assert!(Desk::open(sample("budget.xlsx")).view().show_from(0).is_empty());
}

#[test]
fn colours_land_where_the_file_puts_them() {
    let book = Desk::open(sample("budget.xlsx")).view();
    let near_corner = |name: &str| {
        let area = cell(&book, 0, name).areas[0];
        colour_at(&book, 0, 2.0, area.right() - 1.5, area.y + 2.0)
    };
    assert_eq!(near_corner("A2"), [0x1F, 0x4E, 0x78, 255]);
    assert_eq!(near_corner("B3"), [0xFF, 0xC7, 0xCE, 255]);
    assert_eq!(near_corner("B4"), WHITE);
    let slides = Desk::open(sample("talk.pptx")).view();
    assert_eq!(colour_at(&slides, 2, 1.5, 200.0, 200.0), [0xF2, 0xB1, 0x34, 255]);
    assert_eq!(colour_at(&slides, 1, 1.5, 5.0, 5.0), WHITE);
}

#[test]
fn neighbouring_tiles_fit_together() {
    for (name, zoom) in [("letter.docx", 2.0), ("budget.xlsx", 2.0), ("talk.pptx", 1.0)] {
        let view = Desk::open(sample(name)).view();
        let first = view.paint(0, zoom, Tile { column: 0, row: 0 });
        assert_eq!((first.width, first.height), (TILE, TILE), "{name}");
        assert!(inked(&view, 0, zoom, Tile { column: 0, row: 0 }) > 1000, "{name}");
        let (width, height) = view.page_size(0);
        let columns = (width * zoom).ceil() as u32;
        let last = Tile {
            column: (columns - 1) / TILE,
            row: 0,
        };
        assert_eq!(
            view.paint(0, zoom, last).width,
            columns - last.column * TILE,
            "{name}"
        );
        let beyond = Tile {
            column: 0,
            row: (height * zoom) as u32 / TILE + 1,
        };
        assert_eq!(
            view.paint(0, zoom, beyond),
            office_engine::Raster::default(),
            "{name}"
        );
        assert_eq!(
            view.paint(99, zoom, Tile { column: 0, row: 0 }),
            office_engine::Raster::default(),
            "{name}"
        );
    }
}

#[test]
fn text_that_spills_is_drawn_whole_across_tiles() {
    let view = Desk::open(sample("budget.xlsx")).view();
    let remark = cell(&view, 0, "A10").areas[0];
    let zoom = f64::from(TILE) / (remark.right() + 40.0);
    let row = (remark.y * zoom) as u32 / TILE;
    let raster = view.paint(0, zoom, Tile { column: 1, row });
    let dark = (0..raster.height).any(|y| (0..TILE / 4).any(|x| raster.pixel(x, y).unwrap()[0] < 60));
    assert!(dark);
}

#[test]
fn the_place_in_a_letter_is_found_again_at_any_width() {
    let desk = Desk::open(sample("letter.docx"));
    let wide = desk.view();
    let words =
        |view: &View, from: (f64, f64), to: (f64, f64)| view.place(0, from, to).map(|place| place.text);
    let height = wide.page_size(0).1;
    let spots: Vec<_> = (0..height as u32).step_by(23).map(f64::from).collect();
    for y in &spots {
        let (page, x, found) = wide.find(&wide.reading(0, 0.0, *y)).unwrap();
        assert_eq!((page, x), (0, 0.0));
        assert!((found - y).abs() < 0.01, "{y} came back as {found}");
    }
    assert!(desk.engine.send(Job::Width(200.0)));
    let narrow = desk.view();
    assert_eq!(narrow.find(&wide.reading(0, 0.0, 0.0)), Some((0, 0.0, 0.0)));
    let mut moved = 0;
    for y in &spots[1..] {
        let mut spot = wide.reading(0, 0.0, *y);
        spot.y = 1.0;
        let there = narrow.find(&spot).unwrap().2;
        let here = wide.find(&spot).unwrap().2;
        if let Some(word) = words(&wide, (200.0, here), (200.0, here)) {
            let line = words(&narrow, (0.0, there), (200.0, there + 15.0)).unwrap();
            assert!(line.contains(&word), "{y}: {line} has no {word}");
            moved += u32::from((there - here).abs() > 100.0);
        }
    }
    assert!(moved > 50);
}

#[test]
fn a_place_is_named_after_the_heading_in_view() {
    let view = Desk::open(sample("letter.docx")).view();
    let height = view.page_size(0).1;
    let mut names: Vec<String> = (0..height as u32)
        .map(|y| view.title_in_view(y.into()).unwrap_or_default())
        .collect();
    names.dedup();
    assert_eq!(names, ["", "What to sow"]);
    let title = &view.titles()[0];
    assert_eq!(view.title_in_view(title.y).unwrap(), title.text);
    assert_eq!(view.title_in_view(title.y - 0.1), None);
}

#[test]
fn a_place_in_a_file_that_shrank_is_the_nearest_one_left() {
    let view = Desk::open(sample("letter.docx")).view();
    let height = view.page_size(0).1;
    let last = view.reading(0, 0.0, height);
    let line = |spot: Spot| view.find(&Spot { y: 0.0, ..spot }).unwrap().2;
    let last_line = line(Spot {
        letter: 0,
        ..last.clone()
    });
    assert!(last_line > height * 0.8);
    let lost = Spot {
        paragraph: vec![100_000, 3, 1, 0],
        y: 12.0,
        ..Spot::default()
    };
    assert_eq!(view.find(&lost), Some((0, 0.0, last_line)));
    let middle = view.reading(0, 0.0, 100.0);
    let inside = Spot {
        paragraph: [middle.paragraph.clone(), vec![7, 7, 7]].concat(),
        ..Spot::default()
    };
    let paragraph = Spot { letter: 0, ..middle };
    assert_eq!(line(inside), line(paragraph.clone()));
    let next = Spot {
        paragraph: vec![paragraph.paragraph[0] + 1],
        ..paragraph.clone()
    };
    let past_its_end = line(Spot {
        letter: 1_000_000,
        ..paragraph.clone()
    });
    assert!(line(paragraph) <= past_its_end && past_its_end < line(next));
    assert_eq!(view.find(&Spot { page: 1, ..lost }), Some((0, 0.0, 0.0)));
}

#[test]
fn a_place_in_a_sheet_or_a_talk_is_kept_as_it_is() {
    let sheet = Desk::open(sample("budget.xlsx")).view();
    let spot = sheet.reading(1, 20.0, 40.0);
    assert_eq!((spot.name.as_str(), spot.pages), ("Rows", 2));
    assert_eq!(sheet.find(&spot), Some((1, 20.0, 40.0)));
    for page in [0, 9] {
        let moved = Spot { page, ..spot.clone() };
        assert_eq!(sheet.find(&moved), Some((1, 20.0, 40.0)));
    }
    let renamed = Spot {
        page: 0,
        name: "Costs".to_owned(),
        ..spot.clone()
    };
    assert_eq!(sheet.find(&renamed), Some((0, 20.0, 40.0)));
    let nowhere = sheet.reading(0, f64::NAN, f64::INFINITY);
    assert_eq!((nowhere.x, nowhere.y), (0.0, 0.0));
    let talk = Desk::open(sample("talk.pptx")).view();
    let spot = talk.reading(2, 0.0, -30.0);
    assert_eq!((spot.name.as_str(), spot.pages), ("", 3));
    assert_eq!(talk.find(&spot), Some((2, 0.0, -30.0)));
    assert_eq!(talk.find(&Spot { page: 3, ..spot }), Some((2, 0.0, 0.0)));
}

#[test]
fn a_picture_shows_the_page_from_the_place_it_was_left() {
    let sheet = Desk::open(sample("budget.xlsx")).view();
    let area = cell(&sheet, 0, "B3").areas[0];
    let zoom = f64::from(PICTURE) / 200.0;
    let at = |x: f64, y: f64| sheet.picture(0, area.x, area.y, 200.0).pixel(x as u32, y as u32);
    let inside = ((area.width - 1.5) * zoom, 2.0 * zoom);
    assert_eq!(at(inside.0, inside.1), Some([0xFF, 0xC7, 0xCE, 255]));
    assert_eq!(at(inside.0, inside.1 + area.height * zoom), Some(WHITE));
    let end = sheet.page_size(0).1;
    let past_the_end = sheet.picture(0, 0.0, end + 9.0, 200.0);
    assert_eq!((past_the_end.width, past_the_end.height), (PICTURE, PICTURE));
    assert!(past_the_end.rgba.iter().all(|part| *part == 255));
    for width in [0.0, -1.0, f64::NAN] {
        assert!(sheet
            .picture(0, 0.0, 0.0, width)
            .rgba
            .iter()
            .all(|part| *part == 255));
    }
}

#[test]
fn a_picture_of_a_talk_shows_the_slide_and_the_next_one_with_room_between() {
    let talk = Desk::open(sample("talk.pptx")).view();
    let (width, height) = talk.page_size(0);
    let picture = talk.picture(1, 0.0, 70.0, 5.0);
    let desk = picture.pixel(0, 0);
    let zoom = f64::from(PICTURE - 80) / width;
    let next = 80 + (height * zoom).ceil() as u32;
    assert_ne!(desk, Some(WHITE));
    assert_eq!(picture.pixel(45, 45), Some(WHITE));
    assert_eq!(picture.pixel(PICTURE / 2, next - 20), desk);
    let on_next = |x: f64, y: f64| picture.pixel(40 + (x * zoom) as u32, next + (y * zoom) as u32);
    assert_eq!(on_next(200.0, 200.0), Some([0xF2, 0xB1, 0x34, 255]));
    let last = talk.picture(2, 0.0, 0.0, 5.0);
    assert_eq!(last.pixel(PICTURE / 2, PICTURE - 1), desk);
    let beyond = talk.picture(9, 0.0, 0.0, 5.0);
    assert!(beyond
        .rgba
        .chunks_exact(4)
        .all(|pixel| Some(pixel) == desk.as_ref().map(|c| &c[..])));
}

#[test]
fn files_that_cannot_be_opened_say_why() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(failure(sample("nothing.pdf")), Failure::Unknown);
    assert_eq!(failure(sample("missing.docx")), Failure::Missing);
    let directory = folder.path().join("folder.docx");
    std::fs::create_dir(&directory).unwrap();
    assert_eq!(failure(directory), Failure::Unreadable);
    for name in ["a.docx", "a.xlsx", "a.pptx"] {
        assert_eq!(
            failure_of_bytes(name, b"PK\x03\x04 not a document"),
            Failure::Damaged,
            "{name}"
        );
    }
    for name in ["locked.docx", "locked.xlsx", "locked.pptx"] {
        assert_eq!(failure(sample(name)), Failure::Locked, "{name}");
    }
}

#[test]
fn a_file_over_the_limit_is_not_read() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("huge.docx");
    let most = Limits::for_memory(0).file_bytes;
    std::fs::File::create(&path).unwrap().set_len(most + 1).unwrap();
    assert_eq!(failure(path.clone()), Failure::TooLarge);
    std::fs::File::create(&path).unwrap().set_len(1024).unwrap();
    assert_eq!(failure(path), Failure::Damaged);
}

#[test]
fn a_pipe_does_not_keep_the_reader_waiting() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("pipe.docx");
    let made = std::process::Command::new("mkfifo").arg(&path).status().unwrap();
    assert!(made.success());
    assert_eq!(failure(path), Failure::Unreadable);
}

#[test]
fn printed_pages_are_counted_for_texts_only() {
    let letter = Desk::open(sample("letter.docx"));
    let end = letter.view().reading(0, 0.0, 1e6);
    assert!(letter.engine.send(Job::CountPages));
    let News::Counted(pages) = letter.next() else {
        panic!("expected the printed pages");
    };
    assert_eq!(pages.count(), 4);
    assert_eq!(pages.page_of(&end), 3);
    let talk = Desk::open(sample("talk.pptx"));
    talk.view();
    assert!(talk.engine.send(Job::CountPages));
    assert!(!talk.step(1, Change::Undo).0.counted);
}

#[test]
fn printed_pages_are_counted_again_only_after_a_change_to_the_text() {
    let letter = Desk::open(sample("letter.docx"));
    let count = |number: u64, step: TextStep| {
        assert!(letter.engine.send(Job::Step(number, Change::Text(step))));
        assert!(letter.engine.send(Job::CountPages));
        let before = letter.view().counted;
        assert!(matches!(letter.next(), News::Answered(..)));
        let News::Counted(pages) = letter.next() else {
            panic!("expected the printed pages");
        };
        (before, pages.count())
    };
    assert!(!letter.view().counted);
    assert_eq!(count(1, TextStep::Copy(String::new())), (false, 4));
    assert_eq!(count(2, TextStep::Copy(String::new())), (true, 4));
    let (before, longer) = count(3, TextStep::Paste("Beans\n".repeat(200)));
    assert!(!before && longer > 4, "{longer}");
    assert!(letter.engine.send(Job::Width(300.0)));
    assert!(letter.view().counted);
}

#[test]
fn a_crash_while_working_is_told_as_a_damaged_document() {
    let (tell, news) = channel();
    let crash = move |event| match event {
        News::Shown(_) => panic!("made up"),
        News::Failed(failure) => tell.send(failure).unwrap(),
        News::Answered(..) | News::Told(..) | News::Copied(..) | News::Saved(_) | News::Counted(_) => {}
    };
    let engine = Engine::open(request(sample("talk.pptx")), crash).unwrap();
    assert_eq!(news.recv_timeout(HANG), Ok(Failure::Damaged));
    while engine.send(Job::Width(300.0)) {
        std::thread::yield_now();
    }
}

#[test]
fn a_file_cut_short_or_scrambled_never_crashes_the_opening() {
    for name in [
        "letter.docx",
        "notes.odt",
        "notes.doc",
        "notes.rtf",
        "budget.xlsx",
        "budget.ods",
        "budget.xls",
        "talk.pptx",
        "talk.ppt",
    ] {
        let whole = std::fs::read(sample(name)).unwrap();
        for part in 0..12 {
            let at = whole.len() * part / 12;
            let mut scrambled = whole.clone();
            scrambled[at] ^= 0x55;
            for bytes in [&whole[..at], &scrambled[..]] {
                if let Ok(view) = view_of(name, bytes, Limits::for_memory(0)) {
                    view.paint(0, 0.5, Tile { column: 0, row: 0 });
                }
            }
        }
    }
}

#[test]
fn copied_text_holds_the_results_of_what_was_typed_before() {
    let desk = Desk::open(sample("budget.xlsx"));
    desk.view();
    let typed = Change::Cell {
        page: 0,
        cell: "B3".to_owned(),
        input: "1000".to_owned(),
    };
    let copy = |area: &str| Change::Area {
        page: 0,
        area: area.to_owned(),
        tool: "copy".to_owned(),
        value: String::new(),
    };
    for (number, change) in [typed, copy("D3"), copy("nowhere"), copy("B3")]
        .into_iter()
        .enumerate()
    {
        assert!(desk.engine.send(Job::Step(number as u64 + 1, change)));
    }
    let mut heard = Vec::new();
    while !matches!(heard.last(), Some((4, None))) {
        match desk.next() {
            News::Copied(step, text) => heard.push((step, Some(text))),
            News::Answered(step, _) => heard.push((step, None)),
            _ => {}
        }
    }
    let copied: Vec<_> = heard
        .iter()
        .filter_map(|(step, text)| Some((*step, text.as_deref()?)))
        .collect();
    assert_eq!(copied, [(2, "1,820.00 €\n"), (4, "1,000.00 €\n")]);
}
