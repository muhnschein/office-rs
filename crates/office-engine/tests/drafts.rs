// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic, clippy::panic_in_result_fn)]
use office_core::drafts::{Draft, Drafts, Kept, Losses};
use office_core::Limits;
use office_engine::{
    finish_owed_work, Accepted, Change, Drafting, Engine, Failure, Job, Locale, Loss, News, Question,
    Request, SaveProblem, SlideStep, TextStep, View,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tempfile::TempDir;
use zip::ZipArchive;

const HANG: Duration = Duration::from_mins(2);
const MIB: u64 = 1024 * 1024;
const TITLE: (f64, f64) = (85.0, 100.0);
const NOWHERE: (f64, f64) = (930.0, 20.0);

static HELD: Mutex<()> = Mutex::new(());

struct Desk {
    engine: Engine,
    news: Receiver<News>,
    shown: Arc<View>,
}

struct Place {
    folder: TempDir,
    draft: Draft,
}

impl Place {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/documents");
        for name in [
            "budget.xlsx",
            "letter.docx",
            "pictures.docx",
            "notes.odt",
            "changes.odt",
            "talk.pptx",
        ] {
            fs::copy(samples.join(name), folder.path().join(name)).unwrap();
        }
        let (mut drafts, _) = Drafts::load(Some(folder.path()));
        let draft = drafts.place("").unwrap();
        Self { folder, draft }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn bytes(&self, name: &str) -> Vec<u8> {
        fs::read(self.path(name)).unwrap()
    }

    fn request(&self, name: &str) -> Request {
        Request {
            path: self.path(name),
            width: 400.0,
            limits: Limits::for_memory(0),
            on_start: || {},
            heap_used: || 0,
            heap_taken_here: || 0,
            locale: Locale::default(),
            drafting: Some(Drafting {
                draft: self.draft.clone(),
                pause: HANG,
            }),
        }
    }

    fn open(&self, name: &str) -> Desk {
        Desk::open(self.request(name))
    }
}

impl Desk {
    fn start(request: Request) -> (Engine, Receiver<News>) {
        let (tell, news) = channel();
        let engine = Engine::open(request, move |event| tell.send(event).unwrap_or_default());
        (engine.unwrap(), news)
    }

    fn open(request: Request) -> Self {
        let (engine, news) = Self::start(request);
        let News::Shown(shown) = news.recv_timeout(HANG).unwrap() else {
            panic!("expected a view");
        };
        Self { engine, news, shown }
    }

    fn next(&mut self) -> News {
        loop {
            match self.news.recv_timeout(HANG).unwrap() {
                News::Shown(view) => self.shown = view,
                news => return news,
            }
        }
    }

    fn step(&mut self, change: Change) {
        assert!(self.engine.send(Job::Step(1, change)));
        assert!(matches!(self.next(), News::Answered(1, Ok(()))));
    }

    fn keep_draft(&mut self) -> bool {
        assert!(self.engine.send(Job::KeepDraft));
        let News::Drafted { kept, asked: true } = self.next() else {
            panic!("expected word about the draft");
        };
        kept
    }

    fn save(&mut self, accepted: Accepted) -> Result<(), SaveProblem> {
        assert!(self.engine.send(Job::Save(accepted)));
        let News::Saved(outcome) = self.next() else {
            panic!("expected the save to end");
        };
        outcome
    }
}

fn rent(input: &str) -> Change {
    Change::Cell {
        page: 0,
        cell: "B3".to_owned(),
        input: input.to_owned(),
    }
}

fn paste(text: &str) -> Change {
    Change::Text(TextStep::Paste(text.to_owned()))
}

fn rent_in(view: &View) -> String {
    view.place(0, (0.0, 0.0), (150.0, 45.0)).unwrap().input
}

fn first_line(view: &View) -> String {
    view.place(0, (0.0, 0.0), (400.0, 30.0)).unwrap().text
}

#[test]
fn a_change_is_kept_on_its_own_and_is_there_after_opening_again() {
    let place = Place::new();
    let before = place.bytes("budget.xlsx");
    let mut request = place.request("budget.xlsx");
    let drafting = request.drafting.as_mut().unwrap();
    drafting.pause = Duration::ZERO;
    let mut desk = Desk::open(request);
    desk.step(rent("1000"));
    assert!(matches!(
        desk.next(),
        News::Drafted {
            kept: true,
            asked: false
        }
    ));
    drop(desk);
    assert!(place.bytes("budget.xlsx") == before);

    let mut desk = place.open("budget.xlsx");
    assert_eq!(rent_in(&desk.shown), "1000");
    assert!(desk.shown.unsaved && !desk.shown.can_undo);
    assert_eq!(desk.save(Accepted::default()), Ok(()));
    assert!(!desk.shown.unsaved && !place.draft.exists());
    assert_eq!(rent_in(&place.open("budget.xlsx").shown), "1000");
}

#[test]
fn nothing_is_kept_of_a_document_without_changes() {
    let place = Place::new();
    let mut desk = place.open("budget.xlsx");
    assert!(desk.keep_draft());
    assert!(!place.draft.exists());
    desk.step(rent("1000"));
    assert!(desk.keep_draft());
    assert!(place.draft.exists());
    desk.step(Change::Undo);
    assert!(desk.keep_draft());
    assert!(!place.draft.exists());
}

fn lent_rent(input: &str) -> Change {
    Change::Lend {
        page: 0,
        cell: "B3".to_owned(),
        input: input.to_owned(),
    }
}

#[test]
fn a_lent_value_is_in_the_draft_until_it_is_taken_back() {
    let place = Place::new();
    let mut desk = place.open("budget.xlsx");
    let before = rent_in(&desk.shown);
    desk.step(lent_rent("1000"));
    assert!(desk.keep_draft());
    assert_eq!(rent_in(&place.open("budget.xlsx").shown), "1000");
    desk.step(Change::TakeBack);
    assert!(desk.keep_draft());
    assert!(!place.draft.exists() && !desk.shown.unsaved);
    assert_eq!(rent_in(&place.open("budget.xlsx").shown), before);
}

#[test]
fn a_lent_value_that_was_saved_stays() {
    let place = Place::new();
    let mut desk = place.open("budget.xlsx");
    desk.step(lent_rent("1000"));
    assert_eq!(desk.save(Accepted::default()), Ok(()));
    desk.step(Change::TakeBack);
    assert!(desk.keep_draft());
    assert_eq!(rent_in(&desk.shown), "1000");
    assert!(!desk.shown.unsaved);
}

#[test]
fn another_width_is_no_change_to_keep() {
    let place = Place::new();
    let mut desk = place.open("letter.docx");
    desk.step(paste("Leeks"));
    assert!(desk.keep_draft());
    let written = place.draft.read().unwrap();
    let elsewhere = Kept {
        edited: b"kept as it is".to_vec(),
        ..written
    };
    place
        .draft
        .write(&elsewhere.source, b"", &elsewhere.edited, &elsewhere.losses)
        .unwrap();
    assert!(desk.engine.send(Job::Width(300.0)));
    assert!(desk.keep_draft());
    assert_eq!(place.draft.read().unwrap(), elsewhere);
    desk.step(paste("Leeks"));
    assert!(desk.keep_draft());
    assert!(place.draft.read().unwrap() != elsewhere);
}

fn saved_after(name: &str, changes: [&Change; 3], keep: bool) -> Vec<u8> {
    let place = Place::new();
    let mut desk = place.open(name);
    for change in changes {
        desk.step(change.clone());
        if keep {
            assert!(desk.keep_draft());
            desk = place.open(name);
        }
    }
    assert_eq!(desk.save(Accepted::default()), Ok(()), "{name}");
    place.bytes(name)
}

#[test]
fn a_file_saved_from_a_draft_is_the_same_as_one_saved_at_once() {
    let leeks = ["Leeks, ", "beans, ", "peas "].map(paste);
    let backwards = ["peas ", "beans, ", "Leeks, "].map(paste);
    let rents = ["1000", "1001", "1002"].map(rent);
    for (name, at_once, one_by_one) in [
        ("budget.xlsx", &rents, &rents),
        ("letter.docx", &leeks, &backwards),
        ("pictures.docx", &leeks, &backwards),
    ] {
        let at_once = saved_after(name, at_once.each_ref(), false);
        assert!(
            saved_after(name, one_by_one.each_ref(), true) == at_once,
            "{name}"
        );
    }
}

fn on_cells(page: usize, area: &str, tool: &str, value: &str) -> Change {
    Change::Area {
        page,
        area: area.to_owned(),
        tool: tool.to_owned(),
        value: value.to_owned(),
    }
}

fn on_sheets(page: usize, tool: &str, value: &str) -> Change {
    Change::Sheets {
        page,
        tool: tool.to_owned(),
        value: value.to_owned(),
    }
}

fn cell(page: usize, cell: &str, input: &str) -> Change {
    Change::Cell {
        page,
        cell: cell.to_owned(),
        input: input.to_owned(),
    }
}

fn differences(one: &[u8], other: &[u8]) -> Vec<String> {
    let parts = |bytes: &[u8]| -> BTreeMap<String, Vec<u8>> {
        let mut file = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let count = file.len();
        let read = |at| {
            let mut part = file.by_index(at).unwrap();
            let mut bytes = Vec::new();
            part.read_to_end(&mut bytes).unwrap();
            (part.name().unwrap().to_string(), bytes)
        };
        (0..count).map(read).collect()
    };
    let (one, other) = (parts(one), parts(other));
    let names: BTreeSet<&String> = one.keys().chain(other.keys()).collect();
    let differ = names
        .into_iter()
        .filter(|name| one.get(*name) != other.get(*name));
    differ.cloned().collect()
}

#[test]
fn every_kind_of_change_to_a_sheet_is_in_the_draft_and_saved_from_it_as_at_once() {
    let changes = [
        on_cells(0, "B3:B4", "colour", "FFEB3B"),
        on_cells(0, "B3", "bold", ""),
        on_cells(0, "B3:B4", "number", "0.00"),
        on_cells(0, "B4", "border", "all"),
        on_cells(0, "B3:B5", "fillDown", ""),
        on_cells(0, "B4", "clear", ""),
        on_cells(0, "A4:B4", "paste", "Seeds\t12"),
        on_cells(0, "A2:B5", "sortUp", ""),
        on_cells(0, "4:4", "insertRows", ""),
        on_cells(0, "6:6", "deleteRows", ""),
        on_cells(0, "B:B", "columnWidth", "20"),
        on_cells(0, "B3", "freezePanes", "B3"),
        on_sheets(1, "rename", "Lines"),
        on_sheets(0, "add", ""),
        cell(1, "A1", "=1+1"),
        on_sheets(2, "delete", ""),
    ];
    let saved = |keep: bool| {
        let place = Place::new();
        let mut desk = place.open("budget.xlsx");
        for change in &changes {
            desk.step(change.clone());
            assert!(desk.shown.unsaved, "{change:?}");
            if keep {
                assert!(desk.keep_draft(), "{change:?}");
                desk = place.open("budget.xlsx");
                assert!(desk.shown.unsaved, "{change:?}");
            }
        }
        let Err(SaveProblem::Lossy(losses)) = desk.save(Accepted::default()) else {
            panic!("expected a question about losses");
        };
        let accepted = Accepted {
            changes: false,
            losses: losses.clone(),
        };
        assert_eq!(desk.save(accepted), Ok(()));
        (losses, place.bytes("budget.xlsx"))
    };
    let (at_once, from_draft) = (saved(false), saved(true));
    assert_eq!(at_once.0, from_draft.0);
    assert_eq!(differences(&at_once.1, &from_draft.1), [""; 0]);
}

#[test]
fn a_sheet_undone_before_the_draft_leaves_none() {
    for change in [
        on_cells(0, "B3", "bold", ""),
        on_sheets(0, "add", ""),
        on_sheets(1, "rename", "Lines"),
        on_sheets(1, "delete", ""),
    ] {
        let place = Place::new();
        let mut desk = place.open("budget.xlsx");
        desk.step(change.clone());
        assert!(desk.keep_draft() && place.draft.exists(), "{change:?}");
        desk.step(Change::Undo);
        assert!(desk.keep_draft() && !place.draft.exists(), "{change:?}");
    }
}

#[test]
fn cells_copied_are_no_change_to_keep() {
    let place = Place::new();
    let mut desk = place.open("budget.xlsx");
    assert!(desk.engine.send(Job::Step(1, on_cells(0, "A1:B3", "copy", ""))));
    assert!(matches!(desk.next(), News::CellsCopied(1, text) if !text.is_empty()));
    assert!(matches!(desk.next(), News::Answered(1, Ok(()))));
    assert!(desk.keep_draft());
    assert!(!place.draft.exists());
}

fn sheet_numbers(xlsx: &[u8]) -> Vec<String> {
    let mut list = String::new();
    let mut file = ZipArchive::new(Cursor::new(xlsx)).unwrap();
    let mut part = file.by_name("xl/workbook.xml").unwrap();
    part.read_to_string(&mut list).unwrap();
    let numbers = list.split(" sheetId=\"").skip(1);
    numbers
        .map(|rest| rest.split('"').next().unwrap().to_owned())
        .collect()
}

#[test]
fn a_sheet_added_to_a_draft_never_takes_the_number_of_one_deleted_before() {
    let place = Place::new();
    assert_eq!(sheet_numbers(&place.bytes("budget.xlsx")), ["1", "2", "3"]);
    let mut desk = place.open("budget.xlsx");
    desk.step(on_sheets(1, "delete", ""));
    assert!(desk.keep_draft());
    assert_eq!(sheet_numbers(&place.draft.read().unwrap().edited), ["1", "2"]);
    let mut desk = place.open("budget.xlsx");
    desk.step(on_sheets(0, "add", ""));
    assert!(desk.keep_draft());
    let edited = place.draft.read().unwrap().edited;
    assert_eq!(sheet_numbers(&edited), ["1", "4", "2"]);
}

fn hold(desk: &mut Desk, page: usize, at: (f64, f64)) {
    let spot = desk.shown.spot(page, at.0, at.1).unwrap();
    desk.step(Change::Text(TextStep::Word(spot)));
}

fn slides_saved_after(keep: bool) -> Vec<u8> {
    let place = Place::new();
    let mut desk = place.open("talk.pptx");
    let changes: [fn(&mut Desk); 5] = [
        |desk| {
            hold(desk, 1, TITLE);
            desk.step(paste("Leeks"));
        },
        |desk| {
            hold(desk, 1, NOWHERE);
            desk.step(Change::Slide(SlideStep::New));
            desk.step(paste("Winter"));
        },
        |desk| {
            hold(desk, 0, NOWHERE);
            desk.step(Change::Slide(SlideStep::Duplicate));
        },
        |desk| {
            hold(desk, 2, NOWHERE);
            desk.step(Change::Slide(SlideStep::Hide));
            desk.step(Change::Slide(SlideStep::Background("#ffcc00".to_owned())));
        },
        |desk| {
            hold(desk, 2, NOWHERE);
            desk.step(Change::Slide(SlideStep::Move(0)));
            hold(desk, 4, NOWHERE);
            desk.step(Change::Slide(SlideStep::Delete));
        },
    ];
    for change in changes {
        change(&mut desk);
        if keep {
            assert!(desk.keep_draft());
            desk = place.open("talk.pptx");
            assert!(desk.shown.unsaved);
        }
    }
    assert_eq!(desk.shown.page_count(), 4);
    assert_eq!(desk.save(Accepted::default()), Ok(()));
    place.bytes("talk.pptx")
}

#[test]
fn slides_saved_from_a_draft_have_the_same_content_as_ones_saved_at_once() {
    let at_once = without_numbers(slides_saved_after(false));
    let from_draft = without_numbers(slides_saved_after(true));
    assert!(at_once.iter().any(|part| part.contains("Winter")));
    assert!(from_draft == at_once);
}

fn without_numbers(pptx: Vec<u8>) -> Vec<String> {
    const NUMBER: &str = "<p:cNvPr id=\"";
    let mut file = ZipArchive::new(Cursor::new(pptx)).unwrap();
    let count = file.len();
    let read = |at| {
        let mut part = file.by_index(at).unwrap();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        let words = String::from_utf8_lossy(&bytes).replace("<a:p></a:p>", "<a:p/>");
        let mut pieces = words.split(NUMBER);
        let first = pieces.next().unwrap().to_owned();
        pieces.fold(first, |text, piece| {
            text + NUMBER + piece.trim_start_matches(|letter: char| letter.is_ascii_digit())
        })
    };
    (0..count).map(read).collect()
}

#[test]
fn a_word_held_on_a_slide_is_no_change_to_keep() {
    let place = Place::new();
    let mut desk = place.open("talk.pptx");
    hold(&mut desk, 1, TITLE);
    desk.step(paste("Leeks"));
    assert!(desk.keep_draft());
    let written = place.draft.read().unwrap();
    let marked = b"kept as it is".to_vec();
    place
        .draft
        .write(&written.source, b"", &marked, &written.losses)
        .unwrap();
    hold(&mut desk, 2, TITLE);
    assert!(desk.keep_draft());
    assert!(place.draft.read().unwrap().edited == marked);
}

fn content_of(odt: Vec<u8>) -> String {
    let mut content = String::new();
    let mut file = ZipArchive::new(Cursor::new(odt)).unwrap();
    let mut part = file.by_name("content.xml").unwrap();
    part.read_to_string(&mut content).unwrap();
    content.split_off(content.find("<office:body>").unwrap())
}

#[test]
fn an_odt_saved_from_a_draft_has_the_same_content_as_one_saved_at_once() {
    let at_once = ["Leeks, ", "beans, ", "peas "].map(paste);
    let one_by_one = ["peas ", "beans, ", "Leeks, "].map(paste);
    let at_once = content_of(saved_after("notes.odt", at_once.each_ref(), false));
    let from_draft = content_of(saved_after("notes.odt", one_by_one.each_ref(), true));
    assert!(at_once.contains("Leeks, beans, peas ") && at_once.contains("text:name=\"Harvest\""));
    assert_eq!(from_draft, at_once);
}

fn without_the_first_lines(keep: bool) -> String {
    let place = Place::new();
    let mut desk = place.open("notes.odt");
    let view = Arc::clone(&desk.shown);
    let spot = |y| view.spot(0, 0.0, y).unwrap();
    for step in [
        TextStep::Word(spot(0.0)),
        TextStep::Stretch(spot(60.0)),
        TextStep::Cut(String::new()),
    ] {
        desk.step(Change::Text(step));
    }
    if keep {
        assert!(desk.keep_draft());
        desk = place.open("notes.odt");
    }
    assert_eq!(desk.save(Accepted::default()), Ok(()));
    content_of(place.bytes("notes.odt"))
}

#[test]
fn an_odt_with_lines_deleted_in_its_draft_keeps_its_markup_in_place() {
    let at_once = without_the_first_lines(false);
    assert!(
        !at_once.contains("Beekeeping") && at_once.contains("text:name=\"Harvest\""),
        "{at_once}"
    );
    assert!(without_the_first_lines(true) == at_once);
}

#[test]
fn a_draft_asked_for_is_written_even_when_the_document_closes_at_once() {
    let place = Place::new();
    let held = HELD.lock().unwrap();
    let mut request = place.request("budget.xlsx");
    request.on_start = || drop(HELD.lock().unwrap());
    let (engine, news) = Desk::start(request);
    assert!(engine.send(Job::Step(1, rent("1000"))));
    assert!(engine.send(Job::KeepDraft));
    drop(engine);
    assert!(!finish_owed_work(Duration::ZERO));
    drop(held);
    assert!(finish_owed_work(HANG));
    drop(news);
    assert_eq!(rent_in(&place.open("budget.xlsx").shown), "1000");
}

static CALCULATING: Mutex<()> = Mutex::new(());

fn slow_document() -> u64 {
    if thread::current().name() == Some("document") {
        drop(CALCULATING.lock().unwrap());
    }
    0
}

fn put_back(place: &Place, kept: &Kept) {
    let Kept {
        source,
        original,
        edited,
        losses,
        steps,
    } = kept;
    let draft = &place.draft;
    draft
        .write_with_steps(source, original, edited, losses, steps)
        .unwrap();
}

fn question() -> Question {
    Question {
        page: 0,
        cell: "B3".to_owned(),
        input: "1".to_owned(),
    }
}

fn close_while_calculating(place: &Place) -> Kept {
    let mut request = place.request("budget.xlsx");
    request.heap_used = slow_document;
    let (engine, news) = Desk::start(request);
    assert!(matches!(news.recv_timeout(HANG).unwrap(), News::Shown(_)));
    let calculating = CALCULATING.lock().unwrap();
    for (step, change) in [(1, rent("1000")), (2, cell(0, "B4", "2000"))] {
        assert!(engine.send(Job::Step(step, change)));
        assert!(engine.send(Job::KeepDraft));
    }
    assert!(engine.ask(1, question()));
    while !matches!(news.recv_timeout(HANG).unwrap(), News::Told(1, _)) {}
    let kept = place.draft.read().unwrap();
    drop(calculating);
    drop(engine);
    news.iter().for_each(drop);
    kept
}

fn open_with_steps(place: &Place) -> (Engine, Receiver<News>, Vec<Change>) {
    let (engine, news) = Desk::start(place.request("budget.xlsx"));
    let News::Resumed(steps) = news.recv_timeout(HANG).unwrap() else {
        panic!("expected steps to do again");
    };
    (engine, news, steps)
}

#[test]
fn steps_not_calculated_when_the_app_closes_are_done_again_on_opening() {
    let total = |desk: &Desk| desk.shown.sum(0, "B3:B12").unwrap();
    let place = Place::new();
    let kept = close_while_calculating(&place);
    assert_eq!((kept.steps.len(), kept.edited == kept.original), (2, true));
    assert_eq!(place.draft.read().unwrap().steps.len(), 0);
    let calculated = total(&place.open("budget.xlsx"));

    put_back(&place, &kept);
    let (engine, news, steps) = open_with_steps(&place);
    for (step, change) in (1..).zip(steps) {
        assert!(engine.send(Job::Step(step, change)));
    }
    let News::Shown(shown) = news.recv_timeout(HANG).unwrap() else {
        panic!("expected a view");
    };
    let mut desk = Desk { engine, news, shown };
    assert!(desk.shown.unsaved);
    while !matches!(desk.next(), News::Answered(2, Ok(()))) {}
    assert_eq!(
        (rent_in(&desk.shown), total(&desk)),
        ("1000".to_owned(), calculated.clone())
    );
    assert!(desk.save(Accepted::default()).is_ok());
    assert!(!place.draft.exists());
    assert_eq!(total(&place.open("budget.xlsx")), calculated);
}

#[test]
fn steps_that_made_the_document_fail_are_not_done_again() {
    let place = with_draft("budget.xlsx", rent("1000"));
    let mut kept = place.draft.read().unwrap();
    kept.steps = vec![serde_json::to_value(rent("2000")).unwrap()];
    put_back(&place, &kept);
    assert_eq!(open_with_steps(&place).2, [rent("2000")]);
    place.draft.give_up_steps().unwrap();
    assert_eq!(rent_in(&place.open("budget.xlsx").shown), "1000");
}

#[test]
fn a_refused_step_leaves_no_draft() {
    let place = Place::new();
    let mut desk = place.open("budget.xlsx");
    assert!(desk.engine.send(Job::Step(1, rent("=1+"))));
    assert!(matches!(desk.next(), News::Answered(1, Err(_))));
    assert!(desk.engine.send(Job::KeepDraft));
    assert!(desk.engine.ask(1, question()));
    let told = [desk.next(), desk.next()];
    let kept = |news: &News| matches!(news, News::Drafted { kept: true, .. });
    assert!(told.iter().any(kept) && told.iter().any(|news| matches!(news, News::Told(1, _))));
    assert!(!place.draft.exists());
}

#[test]
fn a_draft_is_written_between_slow_steps_that_wait_in_line() {
    let place = Place::new();
    let held = HELD.lock().unwrap();
    let mut request = place.request("budget.xlsx");
    request.on_start = || drop(HELD.lock().unwrap());
    if let Some(drafting) = &mut request.drafting {
        drafting.pause = Duration::ZERO;
    }
    let (engine, news) = Desk::start(request);
    assert!(engine.send(Job::Step(1, rent("1000"))));
    assert!(engine.send(Job::Step(2, rent("2000"))));
    drop(held);
    let mut told = Vec::new();
    while told.last() != Some(&"answer 2") {
        match news.recv_timeout(HANG).unwrap() {
            News::Answered(1, Ok(())) => told.push("answer 1"),
            News::Answered(2, Ok(())) => told.push("answer 2"),
            News::Drafted {
                kept: true,
                asked: false,
            } => told.push("draft"),
            News::Shown(_) => {}
            _ => panic!("unexpected news"),
        }
    }
    assert_eq!(told, ["answer 1", "draft", "answer 2"]);
}

fn lost_in(place: &Place) -> Vec<Loss> {
    place.draft.read().unwrap().losses.lost
}

fn parts(count: usize) -> SaveProblem {
    SaveProblem::Lossy(vec![Loss::new("parts", count)])
}

#[test]
fn what_an_odt_lost_in_its_draft_is_still_asked_about() {
    let place = with_draft("changes.odt", paste("Leeks "));
    assert_eq!(lost_in(&place), [Loss::new("parts", 1)]);

    let place = with_draft("notes.odt", paste("Leeks "));
    let mut kept = place.draft.read().unwrap();
    assert_eq!(kept.losses, Losses::default());
    kept.losses.lost = vec![Loss::new("parts", 2)];
    place
        .draft
        .write(&kept.source, &kept.original, &kept.edited, &kept.losses)
        .unwrap();
    let mut desk = place.open("notes.odt");
    desk.step(paste("Beans "));
    assert!(desk.keep_draft());
    assert_eq!(lost_in(&place), [Loss::new("parts", 2)]);
    assert_eq!(desk.save(Accepted::default()), Err(parts(2)));
    assert_eq!(desk.save(Accepted::default().and(parts(2))), Ok(()));
}

#[test]
fn a_yes_to_a_loss_lasts_over_a_later_draft() {
    let place = Place::new();
    let mut desk = place.open("changes.odt");
    desk.step(paste("Leeks "));
    assert_eq!(desk.save(Accepted::default()), Err(parts(1)));
    assert_eq!(desk.save(Accepted::default().and(parts(1))), Ok(()));
    desk.step(paste("Beans "));
    assert!(desk.keep_draft());
    let mut desk = place.open("changes.odt");
    assert_eq!(desk.save(Accepted::default()), Ok(()));
    assert!(content_of(place.bytes("changes.odt")).contains("Beans"));
}

fn with_draft(name: &str, change: Change) -> Place {
    let place = Place::new();
    let mut desk = place.open(name);
    desk.step(change);
    assert!(desk.keep_draft());
    place
}

#[test]
fn a_file_changed_since_the_draft_is_told_apart_and_not_replaced_unasked() {
    let place = with_draft("budget.xlsx", rent("1000"));
    let path = place.path("budget.xlsx");
    fs::copy(place.path("letter.docx"), &path).unwrap();

    let mut desk = place.open("budget.xlsx");
    assert_eq!(rent_in(&desk.shown), "1000");
    assert!(matches!(desk.next(), News::Outdated));
    assert_eq!(desk.save(Accepted::default()), Err(SaveProblem::Changed));
    assert!(place.draft.exists());
    assert!(place.bytes("budget.xlsx") == place.bytes("letter.docx"));
    let accepted = Accepted::default().and(SaveProblem::Changed);
    assert_eq!(desk.save(accepted), Ok(()));
    assert_eq!(rent_in(&place.open("budget.xlsx").shown), "1000");
}

#[test]
fn a_file_only_touched_since_the_draft_counts_as_the_same() {
    let place = with_draft("budget.xlsx", rent("1000"));
    let bytes = place.bytes("budget.xlsx");
    fs::remove_file(place.path("budget.xlsx")).unwrap();
    fs::write(place.path("budget.xlsx"), bytes).unwrap();
    let mut desk = place.open("budget.xlsx");
    assert!(desk.keep_draft());
    assert_eq!(desk.save(Accepted::default()), Ok(()));
}

#[test]
fn a_draft_already_saved_when_the_app_died_is_not_offered_again() {
    let place = with_draft("budget.xlsx", rent("1000"));
    let old = place.draft.read().unwrap();
    let mut desk = place.open("budget.xlsx");
    desk.step(rent("1001"));
    fs::rename(place.path("drafts"), place.path("aside")).unwrap();
    fs::create_dir(place.path("drafts")).unwrap();
    assert_eq!(desk.save(Accepted::default()), Ok(()));
    drop(desk);
    let saved = place.bytes("budget.xlsx");
    fs::remove_dir(place.path("drafts")).unwrap();
    fs::rename(place.path("aside"), place.path("drafts")).unwrap();
    assert_eq!(place.draft.read().unwrap(), old);

    assert_eq!(rent_in(&place.open("budget.xlsx").shown), "1000");
    place.draft.announce(fnv(&saved)).unwrap();
    let desk = place.open("budget.xlsx");
    assert_eq!(rent_in(&desk.shown), "1001");
    assert!(!desk.shown.unsaved && !place.draft.exists());
}

#[test]
fn a_save_that_fails_leaves_the_draft_in_force() {
    let place = with_draft("budget.xlsx", rent("1000"));
    fs::copy(place.path("letter.docx"), place.path("budget.xlsx")).unwrap();
    let mut desk = place.open("budget.xlsx");
    assert!(matches!(desk.next(), News::Outdated));
    assert_eq!(desk.save(Accepted::default()), Err(SaveProblem::Changed));
    drop(desk);
    assert!(place.draft.announced().is_some());
    assert_eq!(rent_in(&place.open("budget.xlsx").shown), "1000");
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut print = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        print ^= u64::from(*byte);
        print = print.wrapping_mul(0x100_0000_01b3);
    }
    print
}

#[test]
fn a_draft_outlives_its_file() {
    let place = with_draft("letter.docx", paste("Leeks "));
    let first = place.bytes("letter.docx");
    fs::remove_file(place.path("letter.docx")).unwrap();
    let mut desk = place.open("letter.docx");
    assert!(first_line(&desk.shown).starts_with("Leeks "));
    assert!(desk.keep_draft());
    assert_eq!(desk.save(Accepted::default()), Ok(()));
    assert!(place.bytes("letter.docx") != first);
    let desk = place.open("letter.docx");
    assert!(first_line(&desk.shown).starts_with("Leeks ") && !desk.shown.unsaved);
}

#[test]
fn a_draft_that_can_not_be_opened_says_so_and_stays() {
    let place = with_draft("letter.docx", paste("Leeks "));
    let kept = place.draft.read().unwrap();
    place
        .draft
        .write(&kept.source, b"", b"no document", &kept.losses)
        .unwrap();
    let failure = |place: &Place| {
        let (_engine, news) = Desk::start(place.request("letter.docx"));
        match news.recv_timeout(HANG).unwrap() {
            News::Failed(failure) => failure,
            _ => panic!("expected a failure"),
        }
    };
    assert_eq!(failure(&place), Failure::Draft);
    assert!(place.draft.exists());
    let folder = fs::read_dir(place.path("drafts"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::remove_file(folder.join("edited")).unwrap();
    assert_eq!(failure(&place), Failure::Draft);
    assert_eq!(Failure::Draft.name(), "draft");
}

#[test]
fn a_draft_that_can_not_be_written_is_tried_again() {
    let place = Place::new();
    let mut desk = place.open("budget.xlsx");
    fs::remove_dir_all(place.path("drafts")).unwrap_or_default();
    fs::write(place.path("drafts"), "in the way").unwrap();
    desk.step(rent("1000"));
    assert!(!desk.keep_draft());
    assert!(!desk.keep_draft());
    fs::remove_file(place.path("drafts")).unwrap();
    assert!(desk.keep_draft());
    assert!(place.draft.exists());
}

#[test]
fn a_document_too_large_to_be_written_is_not_kept() {
    let place = Place::new();
    let mut request = place.request("budget.xlsx");
    request.heap_used = || 192 * MIB;
    let mut desk = Desk::open(request);
    desk.step(rent("1000"));
    assert!(!desk.keep_draft());
    assert_eq!(rent_in(&desk.shown), "1000");
}

#[test]
fn without_a_place_for_drafts_changes_are_not_kept() {
    let place = Place::new();
    let mut request = place.request("budget.xlsx");
    request.drafting = None;
    let mut desk = Desk::open(request);
    assert!(desk.keep_draft());
    desk.step(rent("1000"));
    assert!(!desk.keep_draft());
    assert_eq!(desk.save(Accepted::default()), Ok(()));
    assert!(desk.keep_draft());
}
