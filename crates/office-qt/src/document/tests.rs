// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use office_core::Limits;
use office_engine::{view_of, Failure};
use qmetaobject::{QObjectBox, QObjectPinned};
use std::sync::mpsc::{channel, Sender};
use std::thread::ThreadId;

fn open_letter() -> QObjectBox<Document> {
    let document = QObjectBox::new(Document::default());
    document.pinned().get_or_create_cpp_object();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/documents/letter.docx");
    let view = view_of(
        "letter.docx",
        &std::fs::read(path).unwrap(),
        Limits::for_meminfo(""),
    )
    .unwrap();
    document.pinned().borrow_mut().setPath(path.into());
    document.pinned().borrow_mut().setLayoutWidth(400.0);
    document.pinned().borrow_mut().hear(News::Shown(Arc::new(view)));
    document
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
    let document = RefCell::new(Document::default());
    let pinned = unsafe { QObjectPinned::new(&document) };
    pinned.get_or_create_cpp_object();
    OPEN.with(|open| open.borrow_mut().insert(-2, QPointer::from(&*document.borrow())));
    assert!(deliver(-2, News::Failed(Failure::Damaged)).is_none());
    assert_eq!(document.borrow().problem.to_string(), "damaged");
    assert!(deliver(-2, News::Failed(Failure::Empty)).is_some());
    assert_eq!(document.borrow().problem.to_string(), "damaged");
}
