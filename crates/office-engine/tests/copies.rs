// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic, clippy::panic_in_result_fn)]
use office_core::drafts::{Draft, Drafts};
use office_core::{DocumentKind, Limits};
use office_engine::{
    create_blank, finish_owed_work, start_owed_work, Accepted, Change, Drafting, Engine, Job, Locale, Loss,
    News, Request, SaveProblem, TextStep, View,
};
use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const HANG: Duration = Duration::from_mins(2);

const MIB: u64 = 1024 * 1024;
const NO_ROOM: u64 = 4096 * MIB;
const NO_ROOM_TO_COMPARE: u64 = 191 * MIB;

static HEAP_USED: AtomicU64 = AtomicU64::new(0);
static HELD: Mutex<()> = Mutex::new(());

struct Place {
    folder: TempDir,
    draft: Draft,
}

impl Place {
    fn with(names: &[&str]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/documents");
        for name in names {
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

    fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(self.folder.path()).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<String> = names.filter(|name| name != "drafts").collect();
        names.sort();
        names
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
            drafting: None,
        }
    }

    fn open(&self, name: &str) -> Desk {
        Desk::open(self.request(name))
    }

    fn open_drafting(&self, name: &str) -> Desk {
        let drafting = Drafting {
            draft: self.draft.clone(),
            pause: HANG,
        };
        Desk::open(Request {
            drafting: Some(drafting),
            ..self.request(name)
        })
    }

    fn words_in(&self, name: &str) -> String {
        let view = self.open(name).shown;
        view.place(0, (0.0, 0.0), view.page_size(0)).unwrap().text
    }

    fn rent_in(&self, name: &str) -> String {
        rent_in(&self.open(name).shown)
    }
}

struct Desk {
    engine: Engine,
    news: Receiver<News>,
    shown: Arc<View>,
}

impl Desk {
    fn start(request: Request) -> (Engine, Receiver<News>) {
        let (tell, news) = channel();
        let engine = Engine::open(request, move |event| tell.send(event).unwrap_or_default());
        (engine.unwrap(), news)
    }

    fn open(request: Request) -> Self {
        let (engine, news) = Self::start(request);
        let shown = match news.recv_timeout(HANG).unwrap() {
            News::Shown(shown) => shown,
            News::Failed(failure) => panic!("{failure:?}"),
            _ => panic!("expected a view"),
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

    fn write_at_the_top(&mut self, words: &str) {
        let start = self.shown.spot(0, 0.0, 0.0).unwrap();
        self.step(Change::Text(TextStep::Caret(start)));
        self.step(Change::Text(TextStep::Paste(words.to_owned())));
    }

    fn copy_to(&mut self, path: &Path) -> Result<(), SaveProblem> {
        self.copy_accepting(path, &[])
    }

    fn copy_accepting(&mut self, path: &Path, losses: &[Loss]) -> Result<(), SaveProblem> {
        let accepted = Accepted {
            losses: losses.to_vec(),
            ..Accepted::default()
        };
        assert!(self.engine.send(Job::SaveCopy(path.to_owned(), accepted)));
        let News::Copied(told, outcome) = self.next() else {
            panic!("expected the copy to end");
        };
        assert_eq!(told, path);
        outcome
    }

    fn is_file_as_read(&mut self) -> bool {
        assert!(self.engine.send(Job::CheckFile));
        let News::Checked { as_read } = self.next() else {
            panic!("expected the check to end");
        };
        as_read
    }

    fn save(&mut self) -> Result<(), SaveProblem> {
        assert!(self.engine.send(Job::Save(Accepted::default())));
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

fn rent_in(view: &View) -> String {
    view.place(0, (0.0, 0.0), (150.0, 45.0)).unwrap().input
}

fn part(path: &Path, name: &str) -> String {
    let mut archive = ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut text = String::new();
    archive.by_name(name).unwrap().read_to_string(&mut text).unwrap();
    text
}

fn sign(path: &Path) {
    let file = File::options().read(true).write(true).open(path).unwrap();
    let mut signed = ZipWriter::new_append(file).unwrap();
    let name = "META-INF/documentsignatures.xml";
    signed.start_file(name, SimpleFileOptions::default()).unwrap();
    let signature = "<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"/>";
    write!(signed, "<document-signatures>{signature}</document-signatures>").unwrap();
    signed.finish().unwrap();
}

#[test]
fn a_copy_of_an_unchanged_document_has_the_same_bytes() {
    let names = [
        "budget.ods",
        "budget.xls",
        "budget.xlsx",
        "changes.odt",
        "hives.csv",
        "hives.txt",
        "letter.docx",
        "notes.doc",
        "notes.rtf",
        "signed.xlsx",
        "talk.ppt",
        "talk.pptx",
    ];
    let place = Place::with(&names);
    for name in names {
        let copy = place.path("copy");
        let mut desk = Desk::open(Request {
            heap_used: || NO_ROOM,
            ..place.request(name)
        });
        assert_eq!(desk.copy_to(&copy), Ok(()), "{name}");
        assert!(place.bytes("copy") == place.bytes(name), "{name}");
        fs::remove_file(copy).unwrap();
    }
    assert_eq!(place.names(), names);
}

#[test]
fn changes_move_into_the_copy_and_leave_the_file_without_a_draft() {
    let place = Place::with(&["budget.xlsx"]);
    let before = place.bytes("budget.xlsx");
    let mut desk = place.open_drafting("budget.xlsx");
    desk.step(rent("1000"));
    assert!(desk.engine.send(Job::KeepDraft));
    assert!(matches!(desk.next(), News::Drafted { kept: true, .. }));
    assert_eq!(desk.copy_to(&place.path("budget.xlsx")), Err(SaveProblem::Taken));
    assert!(place.draft.exists());
    assert_eq!(desk.copy_to(&place.path("copy.xlsx")), Ok(()));
    assert_eq!(place.rent_in("copy.xlsx"), "1000");
    assert!(place.bytes("budget.xlsx") == before);
    assert!(desk.engine.send(Job::KeepDraft));
    assert!(matches!(desk.next(), News::Drafted { kept: true, .. }));
    assert!(!place.draft.exists());
    assert_eq!(place.names(), ["budget.xlsx", "copy.xlsx"]);

    desk.step(rent("2000"));
    assert!(desk.engine.send(Job::KeepDraft));
    assert!(matches!(desk.next(), News::Drafted { kept: true, .. }));
    drop(desk);
    let mut desk = place.open_drafting("budget.xlsx");
    assert!(desk.shown.unsaved);
    assert_eq!(desk.copy_to(&place.path("second.xlsx")), Ok(()));
    assert_eq!(place.rent_in("second.xlsx"), "2000");
    assert_eq!(desk.save(), Ok(()));
    assert!(place.bytes("budget.xlsx") == place.bytes("second.xlsx"));
}

#[test]
fn a_copy_never_replaces_a_file() {
    let place = Place::with(&["budget.xlsx", "letter.docx"]);
    let theirs = place.bytes("letter.docx");
    let mut desk = place.open("budget.xlsx");
    for _ in 0..2 {
        assert_eq!(desk.copy_to(&place.path("letter.docx")), Err(SaveProblem::Taken));
        assert!(place.bytes("letter.docx") == theirs);
        desk.step(rent("1000"));
    }
    assert_eq!(place.names(), ["budget.xlsx", "letter.docx"]);
}

#[test]
fn a_copy_that_cannot_be_written_leaves_nothing_behind() {
    let place = Place::with(&["budget.xlsx"]);
    let mut desk = place.open("budget.xlsx");
    let closed = place.path("closed");
    fs::create_dir(&closed).unwrap();
    fs::set_permissions(&closed, Permissions::from_mode(0o555)).unwrap();
    assert_eq!(desk.copy_to(&closed.join("a.xlsx")), Err(SaveProblem::ReadOnly));
    assert_eq!(fs::read_dir(&closed).unwrap().count(), 0);
    let gone = place.path("gone").join("a.xlsx");
    assert_eq!(desk.copy_to(&gone), Err(SaveProblem::Unwritable));
    let long = place.path(&"a".repeat(300));
    assert_eq!(desk.copy_to(&long), Err(SaveProblem::Name));
    fs::create_dir(place.path(".alcedo-saving")).unwrap();
    assert!(desk.copy_to(&place.path("a.xlsx")).is_err());
    assert_eq!(place.names(), [".alcedo-saving", "budget.xlsx", "closed"]);
}

#[test]
fn a_file_changed_or_deleted_since_is_copied_as_it_was_opened() {
    let names = [
        "budget.ods",
        "budget.xls",
        "hives.csv",
        "notes.doc",
        "notes.odt",
        "signed.xlsx",
        "talk.ppt",
    ];
    for name in names {
        for deleted in [false, true] {
            let place = Place::with(&["letter.docx", name]);
            if name == "notes.odt" {
                sign(&place.path(name));
            }
            let before = place.bytes(name);
            let mut desk = place.open(name);
            if deleted {
                fs::remove_file(place.path(name)).unwrap();
            } else {
                fs::copy(place.path("letter.docx"), place.path(name)).unwrap();
            }
            assert_eq!(desk.copy_to(&place.path("copy")), Ok(()), "{name}");
            assert!(place.bytes("copy") == before, "{name}");
        }
    }
}

#[test]
fn a_file_deleted_after_a_save_is_copied_as_it_was_saved() {
    let place = Place::with(&["budget.xlsx"]);
    let mut desk = place.open("budget.xlsx");
    desk.step(rent("1000"));
    assert_eq!(desk.save(), Ok(()));
    fs::remove_file(place.path("budget.xlsx")).unwrap();
    assert_eq!(desk.copy_to(&place.path("copy.xlsx")), Ok(()));
    assert_eq!(place.rent_in("copy.xlsx"), "1000");
}

#[test]
fn a_file_replaced_by_one_of_the_same_size_and_date_is_not_the_one_that_was_read() {
    let place = Place::with(&["budget.xlsx"]);
    let path = place.path("budget.xlsx");
    let mut desk = place.open("budget.xlsx");
    assert!(desk.is_file_as_read());
    let ours = place.bytes("budget.xlsx");
    let date = fs::metadata(&path).unwrap().modified().unwrap();
    let mut theirs = ours.clone();
    theirs[40] ^= 1;
    let write = |to: &Path, bytes: &[u8]| {
        fs::write(to, bytes).unwrap();
        let file = OpenOptions::new().write(true).open(to).unwrap();
        file.set_modified(date).unwrap();
    };

    write(&path, &theirs);
    assert!(!desk.is_file_as_read());
    let copy = place.path("copy.xlsx");
    assert_eq!(desk.copy_to(&copy), Ok(()));
    assert!(place.bytes("copy.xlsx") != theirs);
    write(&path, &ours);
    assert!(desk.is_file_as_read());

    write(&place.path("new.xlsx"), &theirs);
    fs::rename(place.path("new.xlsx"), &path).unwrap();
    assert!(!desk.is_file_as_read());
    fs::remove_file(&path).unwrap();
    assert!(!desk.is_file_as_read());
    fs::create_dir(&path).unwrap();
    assert!(!desk.is_file_as_read());
}

#[test]
fn a_file_saved_by_the_app_is_the_one_that_was_read() {
    let place = Place::with(&["budget.xlsx"]);
    let mut desk = place.open("budget.xlsx");
    desk.step(rent("1000"));
    assert!(desk.is_file_as_read());
    assert_eq!(desk.save(), Ok(()));
    assert!(desk.is_file_as_read());
}

#[test]
fn a_copy_that_loses_something_is_written_only_once_that_is_accepted() {
    let place = Place::with(&["signed.xlsx"]);
    let copy = place.path("copy.xlsx");
    let signature = [Loss::new("signatures", 1)];
    let asked = Err(SaveProblem::Lossy(signature.to_vec()));
    let mut desk = place.open_drafting("signed.xlsx");
    desk.step(rent("1000"));
    assert!(desk.engine.send(Job::KeepDraft));
    assert!(matches!(desk.next(), News::Drafted { kept: true, .. }));
    assert_eq!(desk.copy_to(&copy), asked);
    assert_eq!(place.names(), ["signed.xlsx"]);
    assert!(place.draft.exists());
    assert_eq!(desk.copy_accepting(&copy, &signature), Ok(()));
    assert_eq!(place.rent_in("copy.xlsx"), "1000");
    assert!(!place.draft.exists());
    assert_eq!(desk.save(), asked);
}

#[test]
fn changes_to_an_odt_go_into_a_copy_that_is_an_odt_too() {
    let place = Place::with(&["notes.odt"]);
    let before = place.bytes("notes.odt");
    let copy = place.path("copy.odt");
    let mut desk = place.open("notes.odt");
    desk.write_at_the_top("Our ");
    assert_eq!(desk.copy_to(&copy), Ok(()));
    assert!(place.bytes("notes.odt") == before);
    assert_eq!(part(&copy, "mimetype"), "application/vnd.oasis.opendocument.text");
    assert!(part(&copy, "content.xml").contains("text:name=\"Harvest\""));
    assert!(place.words_in("copy.odt").starts_with("Our "));
}

#[test]
fn what_an_odt_would_lose_in_a_copy_is_asked_about_first() {
    let place = Place::with(&["changes.odt"]);
    let copy = place.path("copy.odt");
    let mut desk = place.open("changes.odt");
    desk.write_at_the_top("Our ");
    let Err(SaveProblem::Lossy(lost)) = desk.copy_to(&copy) else {
        panic!("expected a question");
    };
    assert_eq!(lost.iter().map(|loss| &*loss.kind).collect::<Vec<_>>(), ["parts"]);
    assert_eq!(place.names(), ["changes.odt"]);
    assert_eq!(desk.copy_accepting(&copy, &lost), Ok(()));
    assert!(place.words_in("copy.odt").starts_with("Our "));
    assert_eq!(desk.save(), Err(SaveProblem::Lossy(lost)));
}

#[test]
fn a_copy_that_could_not_be_compared_is_asked_about() {
    let place = Place::with(&["budget.xlsx"]);
    let mut desk = Desk::open(Request {
        heap_used: || NO_ROOM_TO_COMPARE,
        ..place.request("budget.xlsx")
    });
    desk.step(rent("1000"));
    let unknown = [Loss::new("unknown", 1)];
    let copy = place.path("copy.xlsx");
    assert_eq!(desk.copy_to(&copy), Err(SaveProblem::Lossy(unknown.to_vec())));
    assert_eq!(desk.copy_accepting(&copy, &unknown), Ok(()));
    assert_eq!(place.rent_in("copy.xlsx"), "1000");
}

#[test]
fn a_copy_that_is_too_large_to_be_written_is_refused() {
    let place = Place::with(&["budget.xlsx"]);
    let mut request = place.request("budget.xlsx");
    request.heap_used = || HEAP_USED.load(Ordering::SeqCst);
    let mut desk = Desk::open(request);
    desk.step(rent("1000"));
    HEAP_USED.store(NO_ROOM, Ordering::SeqCst);
    assert_eq!(desk.copy_to(&place.path("copy.xlsx")), Err(SaveProblem::Memory));
    assert_eq!(place.names(), ["budget.xlsx"]);
}

#[test]
fn a_file_being_made_is_waited_for() {
    let (go_on, held) = channel::<()>();
    let (tell, told) = channel();
    let work = move || {
        held.recv_timeout(HANG).unwrap();
        tell.send(()).unwrap();
    };
    start_owed_work("test", work).unwrap();
    assert!(!finish_owed_work(Duration::ZERO));
    go_on.send(()).unwrap();
    assert!(finish_owed_work(HANG));
    told.try_recv().unwrap();
}

#[test]
fn a_copy_asked_for_is_written_even_when_the_document_closes_at_once() {
    let place = Place::with(&["budget.xlsx"]);
    let held = HELD.lock().unwrap();
    let mut request = place.request("budget.xlsx");
    request.on_start = || drop(HELD.lock().unwrap());
    let (engine, news) = Desk::start(request);
    assert!(engine.send(Job::Step(1, rent("1000"))));
    assert!(engine.send(Job::SaveCopy(place.path("copy.xlsx"), Accepted::default())));
    drop(engine);
    drop(held);
    assert!(finish_owed_work(HANG));
    drop(news);
    assert_eq!(place.rent_in("copy.xlsx"), "1000");
}

#[test]
fn a_new_file_has_the_paper_and_the_language_of_the_phone() {
    let place = Place::with(&[]);
    for (locale, language, page, paper) in [
        (
            "de_DE",
            "de-DE",
            r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
            Some("9"),
        ),
        (
            "en_GB",
            "en-GB",
            r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
            Some("9"),
        ),
        ("en_US", "en-US", r#"<w:pgSz w:w="12240" w:h="15840"/>"#, None),
    ] {
        let named = |extension: &str| place.path(&format!("{locale}.{extension}"));
        for kind in DocumentKind::ALL {
            let extension = kind.of_new_files().extension();
            assert_eq!(create_blank(&named(extension), kind, locale), Ok(()));
        }
        let text = named("docx");
        assert!(part(&text, "word/document.xml").contains(page), "{locale}");
        let spoken = format!(r#"<w:lang w:val="{language}"/>"#);
        assert!(part(&text, "word/styles.xml").contains(&spoken), "{locale}");
        let sheet = part(&named("xlsx"), "xl/worksheets/sheet1.xml");
        let found = sheet
            .split_once("paperSize=\"")
            .and_then(|(_, rest)| rest.get(..1));
        assert_eq!(found, paper, "{locale}");
        let slides = part(&named("pptx"), "ppt/presentation.xml");
        let spoken = format!(r#"<a:defRPr lang="{language}""#);
        assert_eq!(slides.matches(&spoken).count(), 9, "{locale}");
    }
}

#[test]
fn a_new_text_names_its_language_where_word_looks_for_it() {
    let place = Place::with(&[]);
    for (locale, wanted) in [
        ("fi_FI", r#"<w:lang w:val="fi-FI"/>"#),
        ("ar_EG", r#"<w:lang w:val="en-US" w:bidi="ar-EG"/>"#),
        ("he_IL", r#"<w:lang w:val="en-US" w:bidi="he-IL"/>"#),
        ("ja_JP", r#"<w:lang w:val="en-US" w:eastAsia="ja-JP"/>"#),
        ("zh_CN", r#"<w:lang w:val="en-US" w:eastAsia="zh-CN"/>"#),
    ] {
        let path = place.path(&format!("{locale}.docx"));
        create_blank(&path, DocumentKind::Text, locale).unwrap();
        let styles = part(&path, "word/styles.xml");
        let (_, rest) = styles.split_once("<w:lang").unwrap();
        let (language, _) = rest.split_once("/>").unwrap();
        assert_eq!(format!("<w:lang{language}/>"), wanted);
    }
}

#[test]
fn a_new_file_names_only_a_font_that_word_has_too() {
    let place = Place::with(&[]);
    for (kind, name, parts) in [
        (
            DocumentKind::Text,
            "a.docx",
            ["word/styles.xml", "word/theme/theme1.xml"],
        ),
        (
            DocumentKind::Sheet,
            "a.xlsx",
            ["xl/styles.xml", "xl/theme/theme1.xml"],
        ),
        (
            DocumentKind::Slides,
            "a.pptx",
            ["ppt/theme/theme1.xml", "ppt/slideMasters/slideMaster1.xml"],
        ),
    ] {
        create_blank(&place.path(name), kind, "fi_FI").unwrap();
        for wanted in parts {
            let found = part(&place.path(name), wanted);
            assert!(!found.contains("\"Inter\""), "{wanted}");
        }
        assert!(
            part(&place.path(name), parts[0]).contains("\"Calibri\""),
            "{name}"
        );
    }
}

#[test]
fn a_new_file_opens_empty_and_takes_changes() {
    let place = Place::with(&[]);
    let leeks = Change::Text(TextStep::Paste("Leeks".to_owned()));
    for (kind, name, change) in [
        (DocumentKind::Text, "a.docx", Some(leeks)),
        (DocumentKind::Sheet, "a.xlsx", Some(rent("1000"))),
        (DocumentKind::Slides, "a.pptx", None),
    ] {
        create_blank(&place.path(name), kind, "fi_FI").unwrap();
        let mut desk = place.open(name);
        assert_eq!(desk.shown.page_count(), 1, "{name}");
        assert!(!desk.shown.unsaved && !desk.shown.can_undo, "{name}");
        if let Some(change) = change {
            desk.step(change);
            assert!(desk.shown.unsaved, "{name}");
        }
        assert_eq!(desk.save(), Ok(()), "{name}");
        assert!(!desk.shown.unsaved, "{name}");
    }
    let sheet = place.open("a.xlsx").shown;
    assert_eq!(sheet.place(0, (0.0, 0.0), (80.0, 45.0)).unwrap().input, "1000");
    let text = place.open("a.docx").shown;
    let line = text.place(0, (0.0, 0.0), (400.0, 30.0)).unwrap();
    assert_eq!(line.text, "Leeks");
}

#[test]
fn a_new_file_never_replaces_another() {
    let place = Place::with(&["budget.xlsx"]);
    let before = place.bytes("budget.xlsx");
    let taken = create_blank(&place.path("budget.xlsx"), DocumentKind::Sheet, "fi_FI");
    assert_eq!(taken, Err(SaveProblem::Taken));
    assert!(place.bytes("budget.xlsx") == before);
}
