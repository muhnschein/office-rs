// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::significant_drop_tightening)]
use super::*;
use office_core::drafts::{Losses, Source};
use office_core::Limits;
use office_engine::{view_of, Failure, SaveProblem};
use qmetaobject::{QObjectBox, QObjectPinned};
use std::ops::Deref;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;
use std::time::Duration;
use tempfile::TempDir;

static DATA: LazyLock<TempDir> = LazyLock::new(|| {
    let data = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_DATA_HOME", data.path());
    data
});

const LETTER: &[u8] = include_bytes!("../../../../tests/documents/letter.docx");

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Letter {
    document: QObjectBox<Document>,
    _alone: MutexGuard<'static, ()>,
}

impl Deref for Letter {
    type Target = QObjectBox<Document>;

    fn deref(&self) -> &QObjectBox<Document> {
        &self.document
    }
}

fn open_letter() -> Letter {
    static LETTERS: AtomicUsize = AtomicUsize::new(0);
    let alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let number = LETTERS.fetch_add(1, Ordering::Relaxed);
    let path = DATA.path().join(format!("letter {number}.docx"));
    let sample = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/documents/letter.docx");
    std::fs::copy(sample, &path).unwrap();
    let document = QObjectBox::new(Document::default());
    document.pinned().get_or_create_cpp_object();
    let view = view_of(
        "letter.docx",
        &std::fs::read(&path).unwrap(),
        Limits::for_meminfo(""),
    )
    .unwrap();
    document
        .pinned()
        .borrow_mut()
        .setPath(path.to_str().unwrap().into());
    document.pinned().borrow_mut().setLayoutWidth(400.0);
    document.pinned().borrow_mut().hear(News::Shown(Arc::new(view)));
    Letter {
        document,
        _alone: alone,
    }
}

#[test]
fn a_letter_that_fails_after_a_tap_drops_the_held_keys_and_takes_no_more() {
    let letter = open_letter();
    let letter = letter.pinned();
    let document = letter.borrow();
    document.tap(1.0, 40.0);
    assert!(document.write(Input::Typed("a".to_owned())));
    assert!(document.isMoving() && document.isWorking());
    letter.borrow_mut().hear(News::Failed(Failure::Damaged));
    assert_eq!(document.status.to_string(), FAILED);
    assert!(!document.isMoving() && !document.isWorking());
    assert!(!document.write(Input::Typed("b".to_owned())));
    assert_eq!(document.typing().text(), "");
    assert_eq!(document.undo(), 0);
    assert_eq!(document.problem.to_string(), CHANGES_LOST);
}

const NO_DRAWING: Exhausted = Exhausted {
    documents: false,
    drawing: true,
};

#[test]
fn a_letter_with_changes_outlives_the_drawing_and_says_when_they_are_lost() {
    let letter = open_letter();
    let letter = letter.pinned();
    let document = letter.borrow();
    document.write(Input::Typed("a".to_owned()));
    let shown = || (document.status.to_string(), document.problem.to_string());
    let ready = || (READY.to_owned(), String::new());
    run_short(NO_DRAWING);
    assert_eq!(shown(), ready());
    assert!(document.isUnsaved() && document.write(Input::Typed("b".to_owned())));
    run_short(Exhausted {
        documents: true,
        ..NO_DRAWING
    });
    let lost = (FAILED.to_owned(), CHANGES_LOST.to_owned());
    assert_eq!(shown(), lost);
    assert!(!document.isUnsaved());
    letter.borrow_mut().fail(OUT_OF_MEMORY);
    assert_eq!(shown(), lost);
}

#[test]
fn a_letter_without_changes_closes_when_it_can_not_be_drawn() {
    let letter = open_letter();
    let letter = letter.pinned();
    run_short(NO_DRAWING);
    let problem = letter.borrow().problem.to_string();
    assert_eq!(
        (letter.borrow().status.to_string().as_str(), problem.as_str()),
        (FAILED, OUT_OF_MEMORY)
    );
}

#[test]
fn a_document_that_fails_at_a_step_gives_up_the_steps_in_its_draft() {
    for (steps, given_up) in [(0, false), (1, true)] {
        let letter = open_letter();
        let letter = letter.pinned();
        let draft = letter.borrow().draft.clone().unwrap();
        let (source, losses) = (Source::default(), Losses::default());
        draft
            .write_with_steps(&source, LETTER, LETTER, &losses, &["step".into()])
            .unwrap();
        letter.borrow_mut().hear(News::Resumed(vec![Change::Undo; steps]));
        letter.borrow_mut().hear(News::Failed(Failure::Damaged));
        assert_eq!(draft.has_given_up_steps(), given_up);
    }
}

#[test]
fn steps_left_from_last_time_are_sent_again_and_the_wait_for_them_ends() {
    let letter = open_letter();
    let letter = letter.pinned();
    let cell = Change::Cell {
        page: 0,
        cell: "A1".to_owned(),
        input: "1".to_owned(),
    };
    letter.borrow_mut().hear(News::Resumed(vec![cell.clone(), cell]));
    assert_eq!(letter.borrow().sent.get(), 2);
    assert!(letter.borrow().isUnsaved());
    assert!(letter.borrow().isWorking() && letter.borrow().worked.get());
    letter.borrow_mut().hear(News::Answered(2, Ok(())));
    assert!(!letter.borrow().isWorking() && !letter.borrow().worked.get());
}

const KEPT: News = News::Drafted {
    kept: true,
    asked: true,
};

#[test]
fn a_letter_changed_while_its_draft_is_written_waits_for_another() {
    let letter = open_letter();
    let letter = letter.pinned();
    letter.borrow_mut().keepDraft();
    assert!(!letter.borrow().drafting);
    letter.borrow().write(Input::Typed("a".to_owned()));
    letter.borrow_mut().keepDraft();
    letter.borrow().write(Input::Typed("b".to_owned()));
    letter.borrow_mut().keepDraft();
    letter.borrow_mut().hear(KEPT);
    assert!(letter.borrow().drafting && !letter.borrow().drafted);
    letter.borrow_mut().hear(KEPT);
    assert!(!letter.borrow().drafting && letter.borrow().drafted);
    letter.borrow_mut().keepDraft();
    letter.borrow_mut().hear(News::Drafted {
        kept: false,
        asked: true,
    });
    assert!(!letter.borrow().drafting && !letter.borrow().drafted);
}

#[test]
fn letters_held_back_by_a_tap_get_a_draft_of_their_own() {
    let letter = open_letter();
    let letter = letter.pinned();
    letter.borrow().tap(1.0, 40.0);
    letter.borrow_mut().keepDraft();
    assert_eq!(letter.borrow().drafts_asked, 1);
    letter.borrow_mut().hear(KEPT);
    assert!(!letter.borrow().drafting);
    letter.borrow().write(Input::Typed("a".to_owned()));
    letter.borrow_mut().keepDraft();
    letter.borrow_mut().hear(KEPT);
    assert!(letter.borrow().drafting && !letter.borrow().drafted);
    let mut answer = view_of("letter.docx", LETTER, Limits::for_meminfo("")).unwrap();
    answer.last_step = letter.borrow().sent.get();
    letter.borrow_mut().hear(News::Shown(Arc::new(answer)));
    assert_eq!(letter.borrow().drafts_asked, 1);
    letter.borrow_mut().hear(KEPT);
    assert!(!letter.borrow().drafting && letter.borrow().drafted);
}

#[test]
fn a_draft_that_fails_is_told_again_after_a_save() {
    const NOT_KEPT: News = News::Drafted {
        kept: false,
        asked: false,
    };
    let letter = open_letter();
    let letter = letter.pinned();
    letter.borrow_mut().hear(NOT_KEPT);
    assert!(letter.borrow().told_undrafted);
    letter.borrow_mut().hear(News::Saved(Err(SaveProblem::Full)));
    assert!(letter.borrow().told_undrafted);
    letter.borrow_mut().hear(News::Saved(Ok(())));
    assert!(!letter.borrow().told_undrafted);
}

#[test]
fn words_pasted_right_before_closing_are_in_the_draft() {
    let letter = open_letter();
    let letter = letter.pinned();
    letter.borrow().paste("Pasted last. ".into());
    assert!(letter.borrow().isMoving());
    letter.borrow_mut().keepDraft();
    assert!(office_engine::finish_owed_work(Duration::from_mins(1)));
    let draft = letter.borrow().draft.clone().unwrap();
    let kept = draft.read().unwrap();
    let view = view_of("letter.docx", &kept.edited, Limits::for_meminfo("")).unwrap();
    let paragraph = &view.writing().unwrap().paragraph;
    assert!(paragraph.text.starts_with("Pasted last. "), "{}", paragraph.text);
}

fn fail_with_draft(news: &[bool]) -> String {
    let letter = open_letter();
    let letter = letter.pinned();
    letter.borrow().write(Input::Typed("a".to_owned()));
    let draft = letter.borrow().draft.clone().unwrap();
    draft
        .write(&Source::default(), b"", b"", &Losses::default())
        .unwrap();
    for kept in news {
        letter.borrow_mut().hear(News::Drafted {
            kept: *kept,
            asked: false,
        });
    }
    letter.borrow_mut().fail(OUT_OF_MEMORY);
    let problem = letter.borrow().problem.to_string();
    problem
}

#[test]
fn changes_count_as_kept_only_if_the_last_draft_was_written() {
    assert_eq!(fail_with_draft(&[true]), CHANGES_KEPT);
    assert_eq!(fail_with_draft(&[true, false]), CHANGES_LOST);
    assert_eq!(fail_with_draft(&[false, true]), CHANGES_KEPT);
}

#[test]
fn a_draft_that_is_gone_is_forgotten_once_the_letter_is_open_or_failed() {
    let show = |letter: QObjectPinned<Document>| {
        let view = desk::view(letter.borrow().number).unwrap();
        letter.borrow_mut().status = OPENING.into();
        letter.borrow_mut().hear(News::Shown(view));
    };
    let fail = |letter: QObjectPinned<Document>| letter.borrow_mut().fail(OUT_OF_MEMORY);
    let ends: [fn(QObjectPinned<Document>); 2] = [show, fail];
    for end in ends {
        let letter = open_letter();
        let path = letter.pinned().borrow().path.to_string();
        let draft = letter.pinned().borrow().draft.clone().unwrap();
        draft
            .write(&Source::default(), b"", b"", &Losses::default())
            .unwrap();
        letter.pinned().borrow().note_draft();
        draft.discard().unwrap();
        assert_eq!(recent::draft_place(&path), Some(draft.clone()));
        end(letter.pinned());
        assert_ne!(recent::draft_place(&path), Some(draft));
    }
}

#[test]
fn no_picture_is_taken_of_changes_that_were_not_kept() {
    let letter = open_letter();
    let letter = letter.pinned();
    letter.borrow().write(Input::Typed("a".to_owned()));
    letter.borrow_mut().keepDraft();
    letter.borrow_mut().picture(0, 0.0, 0.0, 400.0);
    assert!(letter.borrow().held_picture.is_some());
    letter.borrow_mut().hear(News::Drafted {
        kept: false,
        asked: true,
    });
    assert!(letter.borrow().held_picture.is_none() && letter.borrow().told_undrafted);
    assert_eq!(recent::picture_under_way(), None);
}

#[test]
fn a_picture_is_taken_once_the_changes_are_kept() {
    let letter = open_letter();
    let letter = letter.pinned();
    letter.borrow().write(Input::Typed("a".to_owned()));
    letter.borrow_mut().keepDraft();
    letter.borrow_mut().picture(0, 0.0, 0.0, 400.0);
    assert_eq!(recent::picture_under_way(), None);
    letter.borrow_mut().hear(News::Drafted {
        kept: true,
        asked: true,
    });
    let path = letter.borrow().path.to_string();
    assert_eq!(recent::picture_under_way(), Some(path));
}

#[test]
fn the_heading_of_a_changed_letter_is_listed_once_a_draft_is_written() {
    for (kept, listed) in [(true, "What to sow"), (false, "")] {
        let letter = open_letter();
        let letter = letter.pinned();
        let path = letter.borrow().path.to_string();
        let name = || recent::find(&path).unwrap().name;
        letter.borrow_mut().remember(0, 0.0, 0.0);
        letter.borrow().write(Input::Typed("a".to_owned()));
        letter.borrow_mut().remember(0, 0.0, 300.0);
        letter.borrow_mut().hear(News::Drafted { kept, asked: false });
        letter.borrow_mut().keepDraft();
        letter.borrow_mut().remember(0, 0.0, 300.0);
        assert_eq!(name(), "");
        letter.borrow_mut().hear(News::Drafted { kept, asked: true });
        assert_eq!(name(), listed);
        letter.borrow_mut().hear(KEPT);
        assert_eq!(name(), listed);
    }
}

#[test]
fn a_letter_still_opening_has_nothing_to_keep() {
    let letter = open_letter();
    let letter = letter.pinned();
    let draft = letter.borrow().draft.clone().unwrap();
    draft
        .write(&Source::default(), b"", b"", &Losses::default())
        .unwrap();
    letter.borrow_mut().status = OPENING.into();
    letter.borrow_mut().keepDraft();
    assert!(!letter.borrow().drafting);
    letter.borrow_mut().status = READY.into();
    letter.borrow_mut().keepDraft();
    assert!(letter.borrow().drafting);
}

#[test]
fn a_view_older_than_the_newest_key_does_not_answer_the_keyboard() {
    let letter = open_letter();
    let letter = letter.pinned();
    let document = letter.borrow();
    let before = document.typing().text();
    let shown = desk::view(document.number).unwrap();
    document.write(Input::Typed("a".to_owned()));
    letter.borrow_mut().hear(News::Shown(shown));
    assert_eq!(document.typing().text(), format!("a{before}"));
}

struct Heavy(Sender<ThreadId>);

impl Drop for Heavy {
    fn drop(&mut self) {
        self.0.send(thread::current().id()).unwrap();
    }
}

#[test]
fn what_nobody_wants_is_freed_on_another_thread() {
    let (freed, on) = channel();
    let_go(Some(Heavy(freed)));
    assert_ne!(on.recv().unwrap(), thread::current().id());
}

#[test]
fn news_for_a_document_that_is_gone_or_has_failed_comes_back() {
    assert!(deliver(-1, News::Failed(Failure::Damaged)).is_some());
    let document = QObjectBox::new(Document::default());
    let document = document.pinned();
    document.get_or_create_cpp_object();
    OPEN.with(|open| open.borrow_mut().insert(-2, QPointer::from(document.borrow())));
    assert!(deliver(-2, News::Failed(Failure::Damaged)).is_none());
    assert_eq!(document.borrow().problem.to_string(), "damaged");
    assert!(deliver(-2, News::Failed(Failure::Empty)).is_some());
    assert_eq!(document.borrow().problem.to_string(), "damaged");
}
