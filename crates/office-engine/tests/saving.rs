// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic)]
use office_core::recent::Stamp;
use office_core::typing::Edit;
use office_core::Limits;
use office_engine::{
    Accepted, Change, Engine, Job, Locale, Loss, News, Refusal, Request, SaveProblem, TextStep, View,
};
use std::fs::{self, File, Permissions};
use std::io::{Read, Write};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tempfile::TempDir;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const HANG: Duration = Duration::from_secs(120);

type Outcome = Result<(), SaveProblem>;

struct Desk {
    engine: Engine,
    news: Receiver<News>,
    shown: Arc<View>,
}

fn folder_with(names: &[&str]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/documents");
    for name in names {
        fs::copy(samples.join(name), folder.path().join(name)).unwrap();
    }
    folder
}

fn names_in(folder: &TempDir) -> Vec<String> {
    let entries = fs::read_dir(folder.path()).unwrap();
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn view_of(news: News) -> Arc<View> {
    match news {
        News::Shown(view) => view,
        News::Failed(failure) => panic!("{failure:?}"),
        News::Answered(..) | News::Told(..) | News::Copied(..) | News::Saved(_) | News::Counted(_) => {
            panic!("expected a view")
        }
    }
}

impl Desk {
    fn open(path: PathBuf) -> Desk {
        Desk::open_with(path, || 0)
    }

    fn open_with(path: PathBuf, heap_used: fn() -> u64) -> Desk {
        Desk::open_counting(path, heap_used, || 0)
    }

    fn open_counting(path: PathBuf, heap_used: fn() -> u64, heap_taken_here: fn() -> i64) -> Desk {
        let (tell, news) = channel();
        let request = Request {
            path,
            width: 400.0,
            limits: Limits::for_memory(0),
            on_start: || {},
            heap_used,
            heap_taken_here,
            locale: Locale::default(),
        };
        let engine = Engine::open(request, move |event| tell.send(event).unwrap_or_default()).unwrap();
        let shown = view_of(news.recv_timeout(HANG).unwrap());
        Desk { engine, news, shown }
    }

    fn step(&mut self, change: Change) {
        assert!(self.engine.send(Job::Step(1, change)));
        self.shown = view_of(self.news.recv_timeout(HANG).unwrap());
        loop {
            match self.news.recv_timeout(HANG).unwrap() {
                News::Shown(view) => self.shown = view,
                News::Answered(1, Ok(())) => return,
                _ => panic!("expected the step to be done"),
            }
        }
    }

    fn set_rent(&mut self, input: &str) {
        self.step(rent(input));
    }

    fn save_with(&mut self, accepted: Accepted) -> Outcome {
        assert!(self.engine.send(Job::Save(accepted)));
        loop {
            match self.news.recv_timeout(HANG).unwrap() {
                News::Shown(view) => self.shown = view,
                News::Saved(outcome) => return outcome,
                News::Failed(_)
                | News::Answered(..)
                | News::Told(..)
                | News::Copied(..)
                | News::Counted(_) => {
                    panic!("expected the save to end")
                }
            }
        }
    }

    fn save(&mut self) -> Outcome {
        self.save_with(Accepted::default())
    }
}

fn rent(input: &str) -> Change {
    Change::Cell {
        page: 0,
        cell: "B3".to_owned(),
        input: input.to_owned(),
    }
}

fn rent_in(view: &View) -> String {
    view.place(0, (0.0, 0.0), (150.0, 45.0)).unwrap().input
}

fn rent_on_disk(path: PathBuf) -> String {
    rent_in(&Desk::open(path).shown)
}

#[test]
fn a_saved_change_is_there_when_the_file_is_opened_again() {
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("budget.xlsx");
    let mut desk = Desk::open(path.clone());
    assert_eq!(
        (rent_in(&desk.shown).as_str(), desk.shown.unsaved),
        ("820", false)
    );
    desk.set_rent("1000");
    assert!(desk.shown.unsaved);
    assert_eq!(rent_on_disk(path.clone()), "820");
    assert_eq!(desk.save(), Ok(()));
    assert!(!desk.shown.unsaved);
    assert_eq!(rent_on_disk(path.clone()), "1000");
    desk.set_rent("1001");
    assert_eq!(desk.save(), Ok(()));
    assert_eq!(rent_on_disk(path), "1001");
    assert_eq!(names_in(&folder), ["budget.xlsx"]);
}

fn sheets(page: usize, tool: &str, value: &str) -> Change {
    Change::Sheets {
        page,
        tool: tool.to_owned(),
        value: value.to_owned(),
    }
}

fn sheet_names(view: &View) -> Vec<String> {
    (0..view.page_count())
        .map(|page| view.page_name(page).to_owned())
        .collect()
}

#[test]
fn sheets_added_renamed_and_deleted_are_so_in_the_file() {
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("budget.xlsx");
    let on_disk = || Desk::open(path.clone()).shown;
    let mut desk = Desk::open(path.clone());
    let rent = rent_in(&desk.shown);
    for (change, names) in [
        (sheets(0, "add", ""), vec!["Budget", "Sheet1", "Rows"]),
        (
            sheets(1, "rename", "Notes & more"),
            vec!["Budget", "Notes & more", "Rows"],
        ),
        (sheets(2, "delete", ""), vec!["Budget", "Notes & more"]),
        (Change::Undo, vec!["Budget", "Notes & more", "Rows"]),
        (sheets(0, "rename", "2027"), vec!["2027", "Notes & more", "Rows"]),
    ] {
        desk.step(change);
        assert!(desk.shown.unsaved);
        assert_eq!(desk.save(), Ok(()), "{names:?}");
        assert_eq!(sheet_names(&on_disk()), names);
        assert_eq!(rent_in(&on_disk()), rent, "{names:?}");
    }
    let rows = |view: &View| view.page_size(2);
    assert_eq!(rows(&on_disk()), rows(&desk.shown));
}

#[test]
fn frozen_panes_stay_in_the_file_until_they_are_unfrozen() {
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("budget.xlsx");
    let on_disk = || Desk::open(path.clone()).shown.frozen(0);
    let panes = |tool: &str| Change::Area {
        page: 0,
        area: "B3".to_owned(),
        tool: tool.to_owned(),
        value: "B3".to_owned(),
    };
    let mut desk = Desk::open(path.clone());
    let cell = desk.shown.block(0, "B3", "B3").unwrap().area;
    assert_eq!(on_disk(), None);
    desk.step(panes("freezePanes"));
    assert!(desk.shown.unsaved);
    assert_eq!(desk.save(), Ok(()));
    assert_eq!(on_disk(), Some((cell.x, cell.y)));
    let mut desk = Desk::open(path.clone());
    desk.set_rent("1000");
    assert_eq!(desk.save(), Ok(()));
    assert_eq!(on_disk(), Some((cell.x, cell.y)));
    desk.step(Change::Area {
        page: 0,
        area: "A1".to_owned(),
        tool: "insertRows".to_owned(),
        value: String::new(),
    });
    assert_eq!(desk.save(), Ok(()));
    let moved = desk.shown.block(0, "B4", "B4").unwrap().area;
    assert_eq!(on_disk(), Some((moved.x, moved.y)));
    desk.step(panes("unfreezePanes"));
    assert_eq!(desk.save(), Ok(()));
    assert_eq!(on_disk(), None);
}

#[test]
fn the_view_after_a_save_knows_the_file_as_it_is_now() {
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("budget.xlsx");
    let on_disk = || Some(Stamp::of(&fs::metadata(&path).unwrap()));
    let mut desk = Desk::open(path.clone());
    let first = on_disk();
    assert_eq!(desk.shown.stamp, first);
    desk.set_rent("1000000");
    assert_eq!(desk.shown.stamp, first);
    assert_eq!(desk.save(), Ok(()));
    assert_ne!(on_disk(), first);
    assert_eq!(desk.shown.stamp, on_disk());
}

#[test]
fn an_unchanged_document_keeps_its_bytes_however_often_it_is_saved() {
    let names = ["budget.xlsx", "letter.docx", "talk.pptx"];
    let folder = folder_with(&names);
    for name in names {
        let path = folder.path().join(name);
        let before = fs::read(&path).unwrap();
        let mut desk = Desk::open(path.clone());
        for _ in 0..2 {
            assert_eq!(desk.save(), Ok(()), "{name}");
            assert!(fs::read(&path).unwrap() == before, "{name}");
        }
    }
    assert_eq!(names_in(&folder), names);
}

#[test]
fn undoing_back_to_the_saved_state_leaves_nothing_to_save() {
    let folder = folder_with(&["budget.xlsx"]);
    let mut desk = Desk::open(folder.path().join("budget.xlsx"));
    desk.set_rent("1000");
    assert!(desk.shown.unsaved);
    desk.step(Change::Undo);
    assert!(!desk.shown.unsaved);
    desk.step(Change::Redo);
    desk.save().unwrap();
    desk.step(Change::Undo);
    assert!(desk.shown.unsaved);
    desk.step(Change::Redo);
    assert!(!desk.shown.unsaved);
}

#[test]
fn a_saved_change_undone_and_saved_gives_the_first_file_back() {
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("budget.xlsx");
    let first = fs::read(&path).unwrap();
    let mut desk = Desk::open(path.clone());
    desk.set_rent("1000");
    desk.save().unwrap();
    assert!(fs::read(&path).unwrap() != first);
    desk.step(Change::Undo);
    desk.save().unwrap();
    assert!(fs::read(&path).unwrap() == first);
}

#[test]
fn a_change_made_while_a_save_waits_is_not_taken_for_saved() {
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("budget.xlsx");
    let mut desk = Desk::open(path.clone());
    let save = Job::Save(Accepted::default());
    for job in [Job::Step(1, rent("1")), save, Job::Step(2, rent("2"))] {
        assert!(desk.engine.send(job));
    }
    let mut told = Vec::new();
    while told.last() != Some(&"answer 2".to_owned()) {
        match desk.news.recv_timeout(HANG).unwrap() {
            News::Shown(view) => {
                told.push(format!("rent {} unsaved {}", rent_in(&view), view.unsaved));
                desk.shown = view;
            }
            News::Answered(number, answer) => {
                assert_eq!(answer, Ok(()));
                told.push(format!("answer {number}"));
            }
            News::Saved(outcome) => {
                assert_eq!(outcome, Ok(()));
                told.push("saved".to_owned());
            }
            News::Failed(failure) => panic!("{failure:?}"),
            News::Told(..) | News::Copied(..) => panic!("nothing was asked"),
            News::Counted(_) => panic!("nothing was counted"),
        }
    }
    let (views, ends): (Vec<String>, Vec<String>) =
        told.into_iter().partition(|event| event.starts_with("rent"));
    assert_eq!(ends, ["answer 1", "saved", "answer 2"]);
    assert!(!views.contains(&"rent 2 unsaved false".to_owned()));
    assert_eq!(views.last().unwrap(), "rent 2 unsaved true");
    assert_eq!(rent_on_disk(path), "1");
}

#[test]
fn a_file_changed_by_someone_else_is_only_replaced_when_asked() {
    let folder = folder_with(&["budget.xlsx", "letter.docx"]);
    let path = folder.path().join("budget.xlsx");
    let mut desk = Desk::open(path.clone());
    desk.set_rent("1000");
    fs::copy(folder.path().join("letter.docx"), &path).unwrap();
    let theirs = fs::read(&path).unwrap();
    assert_eq!(desk.save(), Err(SaveProblem::Changed));
    assert!(fs::read(&path).unwrap() == theirs);
    assert!(desk.shown.unsaved);
    assert_eq!(names_in(&folder), ["budget.xlsx", "letter.docx"]);
    let accepted = Accepted::default().and(SaveProblem::Changed);
    assert_eq!(desk.save_with(accepted), Ok(()));
    assert_eq!(rent_on_disk(path), "1000");
}

#[test]
fn a_change_that_keeps_the_length_is_noticed_and_a_new_date_alone_is_none() {
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("budget.xlsx");
    let mut desk = Desk::open(path.clone());
    desk.set_rent("1000");
    let later = SystemTime::now() + Duration::from_secs(60);
    let touch = || {
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(later).unwrap();
    };
    let mut theirs = fs::read(&path).unwrap();
    theirs[40] ^= 1;
    fs::write(&path, &theirs).unwrap();
    touch();
    assert_eq!(desk.save(), Err(SaveProblem::Changed));
    theirs[40] ^= 1;
    fs::write(&path, &theirs).unwrap();
    touch();
    assert_eq!(desk.save(), Ok(()));
}

#[test]
fn a_deleted_file_is_written_again_but_its_folder_is_not() {
    let folder = folder_with(&["budget.xlsx"]);
    let inner = folder.path().join("card");
    fs::create_dir(&inner).unwrap();
    let path = inner.join("budget.xlsx");
    fs::rename(folder.path().join("budget.xlsx"), &path).unwrap();
    let mut desk = Desk::open(path.clone());
    desk.set_rent("1000");
    fs::remove_file(&path).unwrap();
    assert_eq!(desk.save(), Ok(()));
    assert_eq!(rent_on_disk(path), "1000");
    desk.set_rent("1001");
    fs::remove_dir_all(&inner).unwrap();
    assert_eq!(desk.save(), Err(SaveProblem::Unwritable));
    assert!(names_in(&folder).is_empty() && desk.shown.unsaved);
}

#[test]
fn a_read_only_file_or_folder_is_left_alone() {
    let folder = folder_with(&["signed.xlsx"]);
    let path = folder.path().join("signed.xlsx");
    let before = fs::read(&path).unwrap();
    let mut desk = Desk::open(path.clone());
    desk.set_rent("1000");
    for (place, closed, open) in [(path.as_path(), 0o444, 0o644), (folder.path(), 0o555, 0o755)] {
        fs::set_permissions(place, Permissions::from_mode(closed)).unwrap();
        let outcome = desk.save();
        fs::set_permissions(place, Permissions::from_mode(open)).unwrap();
        assert_eq!(outcome, Err(SaveProblem::ReadOnly), "{}", place.display());
        assert!(fs::read(&path).unwrap() == before);
        assert_eq!(names_in(&folder), ["signed.xlsx"]);
    }
    assert_eq!(desk.save(), Err(losing(&["signatures"])));
}

#[test]
fn a_saved_file_keeps_who_may_read_it() {
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("budget.xlsx");
    fs::set_permissions(&path, Permissions::from_mode(0o640)).unwrap();
    let mut desk = Desk::open(path.clone());
    desk.set_rent("1000");
    desk.save().unwrap();
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640);
}

#[test]
fn a_link_stays_a_link_and_its_target_gets_the_change() {
    let folder = folder_with(&["budget.xlsx"]);
    let elsewhere = tempfile::tempdir().unwrap();
    let target = elsewhere.path().join("target.xlsx");
    fs::rename(folder.path().join("budget.xlsx"), &target).unwrap();
    let link = folder.path().join("link.xlsx");
    symlink(&target, &link).unwrap();
    let mut desk = Desk::open(link.clone());
    desk.set_rent("1000");
    assert_eq!(desk.save(), Ok(()));
    assert_eq!(fs::read_link(&link).unwrap(), target);
    assert_eq!(rent_on_disk(target), "1000");
    assert_eq!(names_in(&elsewhere), ["target.xlsx"]);
}

#[test]
fn what_an_interrupted_save_left_behind_goes_with_the_next_one() {
    let folder = folder_with(&["budget.xlsx"]);
    fs::write(folder.path().join(".kirjo-saving"), "half a file").unwrap();
    let mut desk = Desk::open(folder.path().join("budget.xlsx"));
    desk.set_rent("1000");
    assert_eq!(desk.save(), Ok(()));
    assert_eq!(names_in(&folder), ["budget.xlsx"]);
}

const MIB: u64 = 1024 * 1024;

fn losing(kinds: &[&'static str]) -> SaveProblem {
    SaveProblem::Lossy(kinds.iter().map(|&kind| Loss { kind, count: 1 }).collect())
}

fn no_room_to_compare() -> u64 {
    191 * MIB
}

#[test]
fn a_save_that_may_lose_parts_waits_for_a_yes_and_a_yes_lasts() {
    let folder = folder_with(&["budget.xlsx", "letter.docx"]);
    let path = folder.path().join("budget.xlsx");
    let before = fs::read(&path).unwrap();
    let mut desk = Desk::open_with(path.clone(), no_room_to_compare);
    desk.set_rent("1000");
    let lossy = losing(&["unknown"]);
    assert_eq!(desk.save(), Err(lossy.clone()));
    assert!(fs::read(&path).unwrap() == before && desk.shown.unsaved);
    assert_eq!(names_in(&folder), ["budget.xlsx", "letter.docx"]);
    fs::copy(folder.path().join("letter.docx"), &path).unwrap();
    let mut accepted = Accepted::default().and(lossy);
    assert_eq!(desk.save_with(accepted.clone()), Err(SaveProblem::Changed));
    accepted = accepted.and(SaveProblem::Changed);
    assert_eq!(desk.save_with(accepted), Ok(()));
    assert_eq!(rent_on_disk(path.clone()), "1000");
    desk.set_rent("1001");
    assert_eq!(desk.save(), Ok(()));
    assert_eq!(rent_on_disk(path), "1001");
}

#[test]
fn a_signature_goes_only_after_a_yes_to_losing_it() {
    let folder = folder_with(&["signed.xlsx"]);
    let path = folder.path().join("signed.xlsx");
    let before = fs::read(&path).unwrap();
    let mut desk = Desk::open(path.clone());
    desk.set_rent("1000");
    assert_eq!(desk.save(), Err(losing(&["signatures"])));
    let accepted = Accepted::default().and(losing(&["notes"]));
    assert_eq!(desk.save_with(accepted), Err(losing(&["signatures"])));
    assert!(fs::read(&path).unwrap() == before && desk.shown.unsaved);
    let accepted = Accepted::default().and(losing(&["signatures"]));
    assert_eq!(desk.save_with(accepted), Ok(()));
    assert_eq!(rent_on_disk(path.clone()), "1000");
    desk.set_rent("1001");
    assert_eq!(desk.save(), Ok(()));
    assert_eq!(rent_on_disk(path.clone()), "1001");
    fs::write(&path, before).unwrap();
    let accepted = Accepted::default().and(desk.save().unwrap_err());
    assert_eq!(desk.save_with(accepted), Err(losing(&["signatures"])));
}

static HEAP_USED: AtomicU64 = AtomicU64::new(0);

#[test]
fn after_a_yes_only_further_losses_are_asked_about() {
    let folder = folder_with(&["signed.xlsx"]);
    let path = folder.path().join("signed.xlsx");
    let mut desk = Desk::open_with(path.clone(), || HEAP_USED.load(Ordering::Relaxed));
    desk.set_rent("1000");
    let accepted = Accepted::default().and(losing(&["signatures"]));
    assert_eq!(desk.save_with(accepted), Ok(()));
    HEAP_USED.store(no_room_to_compare(), Ordering::Relaxed);
    desk.set_rent("1001");
    assert_eq!(desk.save(), Err(losing(&["unknown"])));
    assert_eq!(rent_on_disk(path), "1000");
}

#[test]
fn words_deleted_on_purpose_are_not_asked_about_again_and_again() {
    let folder = folder_with(&["letter.docx"]);
    let mut desk = Desk::open_with(folder.path().join("letter.docx"), || 184 * MIB);
    let mut accepted = Accepted::default().and(losing(&["unknown"]));
    for _ in 0..3 {
        let start = desk.shown.spot(0, 0.0, 0.0).unwrap();
        desk.step(Change::Text(TextStep::Word(start)));
        desk.step(Change::Text(TextStep::Cut(String::new())));
        assert_eq!(desk.save_with(std::mem::take(&mut accepted)), Ok(()));
    }
}

#[test]
fn a_document_too_large_to_be_written_stays_open_and_whole() {
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("budget.xlsx");
    let before = fs::read(&path).unwrap();
    let mut desk = Desk::open_with(path.clone(), || 192 * MIB);
    desk.set_rent("1000");
    let accepted = Accepted {
        changes: true,
        losses: Vec::new(),
    };
    assert_eq!(desk.save_with(accepted), Err(SaveProblem::Memory));
    assert!(fs::read(&path).unwrap() == before && desk.shown.unsaved);
    desk.set_rent("1001");
    assert_eq!(rent_in(&desk.shown), "1001");
}

#[test]
fn text_written_since_the_opening_counts_as_memory_needed() {
    let folder = folder_with(&["letter.docx"]);
    let mut desk = Desk::open_with(folder.path().join("letter.docx"), || 180 * MIB);
    let paste = |lines: usize| Change::Text(TextStep::Paste("Leeks\n".repeat(lines)));
    desk.step(paste(1000));
    let Err(lossy @ SaveProblem::Lossy(_)) = desk.save() else {
        panic!("a comparison doesn't fit any more");
    };
    let accepted = Accepted::default().and(lossy);
    assert_eq!(desk.save_with(accepted.clone()), Ok(()));
    desk.step(paste(1500));
    assert_eq!(desk.save_with(accepted.clone()), Err(SaveProblem::Memory));
    desk.step(Change::Undo);
    assert_eq!(desk.save_with(accepted), Ok(()));
}

fn rewrite(from: &Path, to: &Path, change: impl Fn(&str, String) -> String) {
    let mut usual = ZipArchive::new(File::open(from).unwrap()).unwrap();
    let mut changed = ZipWriter::new(File::create(to).unwrap());
    for index in 0..usual.len() {
        let mut part = usual.by_index(index).unwrap();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        let name = part.name().unwrap().to_string();
        if let Ok(text) = String::from_utf8(bytes.clone()) {
            bytes = change(&name, text).into_bytes();
        }
        changed.start_file(name, SimpleFileOptions::default()).unwrap();
        changed.write_all(&bytes).unwrap();
    }
    changed.finish().unwrap();
}

fn make_strict(from: &Path, to: &Path) {
    rewrite(from, to, |_, text| {
        text.replace(
            "http://schemas.openxmlformats.org/officeDocument/2006/",
            "http://purl.oclc.org/ooxml/officeDocument/",
        )
        .replace(
            "http://schemas.openxmlformats.org/spreadsheetml/2006/",
            "http://purl.oclc.org/ooxml/spreadsheetml/",
        )
    });
}

fn texts_in(path: &Path) -> String {
    let mut parts = ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut all = String::new();
    for index in 0..parts.len() {
        parts
            .by_index(index)
            .unwrap()
            .read_to_string(&mut all)
            .unwrap_or_default();
    }
    all
}

#[test]
fn a_new_sheet_holds_nothing_of_a_deleted_one_with_the_same_name() {
    const LEFT: &str = "<cellWatches><cellWatch r=\"B7\"/></cellWatches>";
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("watched.xlsx");
    rewrite(&folder.path().join("budget.xlsx"), &path, |name, text| {
        if name == "xl/worksheets/sheet3.xml" {
            text.replace("</worksheet>", &format!("{LEFT}</worksheet>"))
        } else {
            text
        }
    });
    let mut desk = Desk::open(path.clone());
    desk.set_rent("1000");
    assert_eq!(desk.save(), Ok(()));
    assert!(texts_in(&path).contains("cellWatch "));
    desk.step(sheets(1, "delete", ""));
    desk.step(sheets(0, "add", ""));
    desk.step(sheets(1, "rename", "Rows"));
    assert_eq!(desk.save(), Ok(()));
    assert!(!texts_in(&path).contains("cellWatch "));
    assert_eq!(sheet_names(&Desk::open(path).shown), ["Budget", "Rows"]);
}

#[test]
fn a_file_in_the_strict_dialect_loses_nothing_either() {
    let folder = folder_with(&["budget.xlsx"]);
    let path = folder.path().join("strict.xlsx");
    make_strict(&folder.path().join("budget.xlsx"), &path);
    let mut desk = Desk::open(path.clone());
    desk.set_rent("1000");
    assert_eq!(desk.save(), Ok(()));
    assert_eq!(rent_on_disk(path), "1000");
}

fn write_at_the_top(desk: &mut Desk, words: &str) {
    let start = desk.shown.spot(0, 0.0, 0.0).unwrap();
    desk.step(Change::Text(TextStep::Caret(start)));
    desk.step(Change::Text(TextStep::Paste(words.to_owned())));
}

fn words_in(view: &View) -> String {
    view.place(0, (0.0, 0.0), view.page_size(0)).unwrap().text
}

fn xml_in(path: &Path) -> u64 {
    let mut file = ZipArchive::new(File::open(path).unwrap()).unwrap();
    let sizes = (0..file.len()).map(|at| {
        let part = file.by_index(at).unwrap();
        let xml = part.name().unwrap().ends_with(".xml");
        if xml {
            part.size()
        } else {
            0
        }
    });
    sizes.sum()
}

#[test]
fn an_odt_stays_an_odt_and_keeps_its_markup() {
    let folder = folder_with(&["notes.odt"]);
    let path = folder.path().join("notes.odt");
    let mut desk = Desk::open(path.clone());
    for words in ["Our ", "Old "] {
        write_at_the_top(&mut desk, words);
        assert_eq!(desk.save(), Ok(()));
        assert!(!desk.shown.unsaved);
    }
    assert!(words_in(&Desk::open(path.clone()).shown).starts_with("Old Our Beekeeping"));
    let mut file = ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut part = |name: &str| {
        let mut text = String::new();
        file.by_name(name).unwrap().read_to_string(&mut text).unwrap();
        text
    };
    assert_eq!(part("mimetype"), "application/vnd.oasis.opendocument.text");
    assert!(part("content.xml").contains("text:name=\"Harvest\""));
}

#[test]
fn what_an_odt_would_lose_is_asked_about_first_and_once() {
    let folder = folder_with(&["changes.odt"]);
    let path = folder.path().join("changes.odt");
    let before = fs::read(&path).unwrap();
    let mut desk = Desk::open(path.clone());
    write_at_the_top(&mut desk, "Our ");
    assert_eq!(desk.save(), Err(losing(&["parts"])));
    assert!(fs::read(&path).unwrap() == before && desk.shown.unsaved);
    let accepted = Accepted::default().and(losing(&["parts"]));
    assert_eq!(desk.save_with(accepted), Ok(()));
    write_at_the_top(&mut desk, "Old ");
    assert_eq!(desk.save(), Ok(()));
    assert!(words_in(&Desk::open(path).shown).starts_with("Old Our "));
}

#[test]
fn a_signed_odt_is_not_replaced_before_a_yes_to_losing_the_signature() {
    let folder = folder_with(&["notes.odt"]);
    let path = folder.path().join("notes.odt");
    let file = File::options().read(true).write(true).open(&path).unwrap();
    let mut signed = ZipWriter::new_append(file).unwrap();
    signed
        .start_file("META-INF/documentsignatures.xml", SimpleFileOptions::default())
        .unwrap();
    let sign = "<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"/>";
    write!(signed, "<document-signatures>{sign}</document-signatures>").unwrap();
    signed.finish().unwrap();
    let before = fs::read(&path).unwrap();
    let mut desk = Desk::open(path.clone());
    write_at_the_top(&mut desk, "Our ");
    assert_eq!(desk.save(), Err(losing(&["signatures"])));
    assert!(fs::read(&path).unwrap() == before && desk.shown.unsaved);
    let accepted = Accepted::default().and(losing(&["signatures"]));
    assert_eq!(desk.save_with(accepted), Ok(()));
    write_at_the_top(&mut desk, "Old ");
    assert_eq!(desk.save(), Ok(()));
    assert!(words_in(&Desk::open(path).shown).starts_with("Old Our "));
}

static HEAP_BESIDE_ODT: AtomicU64 = AtomicU64::new(0);

#[test]
fn an_odt_is_written_only_with_room_to_open_it_again() {
    let folder = folder_with(&["notes.odt"]);
    let path = folder.path().join("notes.odt");
    let mut desk = Desk::open_with(path.clone(), || HEAP_BESIDE_ODT.load(Ordering::Relaxed));
    write_at_the_top(&mut desk, "Our ");
    let nearly_full = 192 * MIB - 8 * xml_in(&path);
    HEAP_BESIDE_ODT.store(nearly_full, Ordering::Relaxed);
    assert_eq!(desk.save(), Err(SaveProblem::Memory));
    HEAP_BESIDE_ODT.store(0, Ordering::Relaxed);
    assert_eq!(desk.save(), Ok(()));
}

#[test]
fn a_file_that_would_change_its_format_takes_no_changes_but_can_be_copied_from() {
    for name in ["notes.doc", "notes.rtf", "hives.txt"] {
        let folder = folder_with(&[name]);
        let path = folder.path().join(name);
        let before = fs::read(&path).unwrap();
        let mut desk = Desk::open(path.clone());
        let start = desk.shown.spot(0, 0.0, 0.0).unwrap();
        desk.step(Change::Text(TextStep::Word(start)));
        assert_eq!(desk.shown.writing().map(|writing| writing.selecting), Some(true));
        desk.step(Change::Text(TextStep::Copy("Beekeeping".to_owned())));
        for change in [
            TextStep::Paste("Our ".to_owned()),
            TextStep::Cut(String::new()),
            TextStep::Edit(Edit::Backspace),
        ] {
            assert!(desk.engine.send(Job::Step(2, Change::Text(change))));
            desk.shown = view_of(desk.news.recv_timeout(HANG).unwrap());
            let News::Answered(2, answer) = desk.news.recv_timeout(HANG).unwrap() else {
                panic!("expected an answer");
            };
            assert_eq!(answer, Err(Refusal("other format".to_owned())), "{name}");
        }
        assert!(!desk.shown.unsaved);
        assert_eq!(desk.save(), Err(SaveProblem::Refused));
        assert!(fs::read(&path).unwrap() == before, "{name}");
    }
}

static HEAP_LEFT_BY_OTHERS: AtomicU64 = AtomicU64::new(150 * MIB);
static HEAP_TAKEN: AtomicI64 = AtomicI64::new(0);

#[test]
fn memory_freed_by_another_document_does_not_hide_what_this_one_took() {
    let folder = folder_with(&["letter.docx"]);
    let used = || HEAP_LEFT_BY_OTHERS.fetch_min(100 * MIB, Ordering::Relaxed);
    let taken = || HEAP_TAKEN.fetch_add(50 * MIB as i64, Ordering::Relaxed);
    let mut desk = Desk::open_counting(folder.path().join("letter.docx"), used, taken);
    write_at_the_top(&mut desk, "Our ");
    used();
    assert_eq!(desk.save(), Err(SaveProblem::Memory));
}
