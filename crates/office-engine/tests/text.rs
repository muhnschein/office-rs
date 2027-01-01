// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
use office_core::numbers::{self, real, whole};
use office_core::tiles::{Area, Tile};
use office_core::typing::{Edit, Input, Paragraph, Step, Typing, Written};
use office_core::Limits;
use office_engine::{
    Accepted, Align, Change, Engine, Format, Job, Locale, Look, News, Request, Row, Spot, TextStep, View,
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;
use wordcraft_engine::doc::{Document, StoryRef};
use wordcraft_engine::io::{open_bytes, save_bytes};
use wordcraft_engine::Session;

const HANG: Duration = Duration::from_mins(2);
const WIDTH: f64 = 400.0;

type Point = (f64, f64);

struct Desk {
    engine: Engine,
    news: Receiver<News>,
    typing: Typing<Change>,
    view: Arc<View>,
    sent: u64,
    answered: u64,
    refused: Vec<u64>,
    composed: usize,
    folder: tempfile::TempDir,
}

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/documents")
        .join(name)
}

fn made(text: &str, commands: &[(&str, Value)]) -> Document {
    let mut session = Session::new(Document::from_text(text));
    for (command, params) in commands {
        session.run(command, params).unwrap();
    }
    session.doc
}

fn paragraph_of(view: &View) -> &Paragraph {
    &view.writing().unwrap().paragraph
}

fn look(view: &View) -> &Look {
    &view.writing().unwrap().look
}

fn middle(area: &Area) -> Point {
    (area.x + area.width / 2.0, area.y + area.height / 2.0)
}

fn word(view: &View, text: &str) -> Area {
    let (width, height) = view.page_size(0);
    let steps = |to: f64, by: f64| (1..whole(to / by)).map(move |step| real(step) * by);
    let mut points = steps(height, 8.0).flat_map(|y| steps(width, 6.0).map(move |x| (x, y)));
    let found = points.find_map(|at| view.place(0, at, at).filter(|place| place.text == text));
    found.unwrap_or_else(|| panic!("no word {text}")).areas[0]
}

fn before(view: &View, text: &str) -> Point {
    let area = word(view, text);
    (area.x + 0.2, middle(&area).1)
}

fn after(view: &View, text: &str) -> Point {
    let area = word(view, text);
    (area.right() - 0.2, middle(&area).1)
}

fn spot(view: &View, at: Point) -> Spot {
    view.spot(0, at.0, at.1).unwrap()
}

fn written(composed: &str, finished: &str, from: i32, length: i32) -> Input<Change> {
    Input::Written(Written {
        composed: composed.to_owned(),
        finished: finished.to_owned(),
        from,
        length,
        caret: None,
    })
}

fn command(step: TextStep) -> Input<Change> {
    Input::Command(Change::Text(step))
}

impl Desk {
    fn open(path: PathBuf) -> Self {
        Self::with_bytes(&std::fs::read(path).unwrap())
    }

    fn with_bytes(bytes: &[u8]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("made.docx");
        std::fs::write(&path, bytes).unwrap();
        let (tell, news) = channel();
        let request = Request {
            path,
            width: WIDTH,
            limits: Limits::for_memory(0),
            locale: Locale::default(),
            on_start: || {},
            heap_used: || 0,
            drafting: None,
            heap_taken_here: || 0,
        };
        let engine = Engine::open(request, move |event| tell.send(event).unwrap_or_default()).unwrap();
        let News::Shown(view) = news.recv_timeout(HANG).unwrap() else {
            panic!("expected a view");
        };
        let mut desk = Self {
            engine,
            news,
            typing: Typing::default(),
            view,
            sent: 0,
            answered: 0,
            refused: Vec::new(),
            composed: 0,
            folder,
        };
        assert!(desk.typing.adopt(paragraph_of(&desk.view)).is_empty());
        desk
    }

    fn with_document(document: &Document) -> Self {
        Self::with_bytes(&save_bytes("made.docx", document).unwrap())
    }

    fn with_text(text: &str) -> Self {
        Self::with_document(&Document::from_text(text))
    }

    fn at_end_of(text: &str, last: &str) -> Self {
        let mut desk = Self::with_text(text);
        desk.tap_after(last);
        desk
    }

    fn send(&mut self, steps: Vec<Step<Change>>) {
        for step in steps {
            self.sent += 1;
            let change = match step {
                Step::Edit(edit) => Change::Text(TextStep::Edit(edit)),
                Step::Command(change) => change,
            };
            assert!(self.engine.send(Job::Step(self.sent, change)));
        }
    }

    fn give(&mut self, input: Input<Change>) {
        self.composed = match &input {
            Input::Written(written) => written.composed.chars().count(),
            _ => 0,
        };
        let steps = self.typing.give(input);
        self.send(steps);
    }

    fn listen(&mut self) {
        match self.news.recv_timeout(HANG).unwrap() {
            News::Shown(view) => self.view = view,
            News::Answered(number, answer) => {
                assert!(number > self.answered && number <= self.view.last_step);
                self.answered = number;
                if answer.is_err() {
                    self.refused.push(number);
                }
            }
            News::Failed(failure) => panic!("{failure:?}"),
            _ => panic!("unexpected news"),
        }
    }

    fn catch_up(&mut self) {
        while self.answered != self.sent {
            self.listen();
        }
    }

    fn settle(&mut self) {
        loop {
            self.catch_up();
            let steps = self.typing.adopt(paragraph_of(&self.view));
            if steps.is_empty() {
                return;
            }
            self.send(steps);
        }
    }

    fn agree(&mut self) {
        self.catch_up();
        let shown = paragraph_of(&self.view);
        let chars: Vec<char> = shown.text.chars().collect();
        let start = shown.caret - self.composed;
        let settled: String = chars[..start].iter().chain(&chars[shown.caret..]).collect();
        assert_eq!(self.typing.text(), settled);
        let units: usize = chars[..start].iter().map(|c| c.len_utf16()).sum();
        assert_eq!(self.typing.caret(), i32::try_from(units).unwrap());
        self.settle();
        assert!(!self.typing.take_lost_word());
        assert!(self.refused.is_empty());
    }

    fn key(&mut self, input: Input<Change>) {
        self.give(input);
        self.agree();
    }

    fn compose(&mut self, text: &str) {
        for (end, c) in text.char_indices() {
            let so_far = text.get(..end + c.len_utf8()).unwrap();
            self.key(written(so_far, "", 0, 0));
        }
    }

    fn run(&mut self, step: TextStep) {
        self.give(command(step));
        self.settle();
    }

    fn undo(&mut self) {
        self.give(Input::Command(Change::Undo));
        self.settle();
    }

    fn tap(&mut self, at: Point) {
        self.run(TextStep::Caret(spot(&self.view, at)));
    }

    fn tap_after(&mut self, text: &str) {
        self.tap(after(&self.view, text));
    }

    fn hold(&mut self, text: &str) {
        let at = middle(&word(&self.view, text));
        self.run(TextStep::Word(spot(&self.view, at)));
        assert_eq!(self.view.selected_text(), text);
    }

    fn drag(&mut self, at: Point) {
        self.run(TextStep::Drag(spot(&self.view, at)));
    }

    fn select(&mut self, from: &str, to: &str) {
        self.hold(from);
        self.run(TextStep::Stretch(spot(&self.view, after(&self.view, to))));
        self.run(TextStep::Drop);
    }

    fn format(&mut self, format: Format) {
        self.run(TextStep::Format(format));
        assert!(self.refused.is_empty());
    }

    fn next_until_saved(&self) -> News {
        match self.news.recv_timeout(HANG).unwrap() {
            News::Saved(Err(problem)) => panic!("{problem:?}"),
            news @ (News::Shown(_) | News::Saved(Ok(()))) => news,
            _ => panic!("expected the end of saving"),
        }
    }

    fn saved(&mut self) -> Document {
        self.catch_up();
        assert!(self.engine.send(Job::Save(Accepted::default())));
        while let News::Shown(view) = self.next_until_saved() {
            self.view = view;
        }
        let bytes = std::fs::read(self.folder.path().join("made.docx")).unwrap();
        open_bytes("made.docx", &bytes).unwrap()
    }

    fn text(&mut self) -> String {
        self.saved().plain_text(StoryRef::Body)
    }

    fn undo_all(&mut self) -> Vec<String> {
        let mut seen = Vec::new();
        while self.view.can_undo {
            self.undo();
            seen.push(self.text());
        }
        seen
    }
}

#[test]
fn only_a_text_document_can_be_written_in() {
    let letter = Desk::open(sample("letter.docx"));
    let writing = letter.view.writing().unwrap();
    assert_eq!(
        writing.paragraph,
        Paragraph {
            text: "The allotment in spring".to_owned(),
            caret: 0,
            anchor: 0
        }
    );
    assert!(!writing.selecting && writing.composed.is_empty());
    assert!(writing.caret.height > 10.0 && writing.caret == writing.start && writing.caret == writing.end);
    let bytes = std::fs::read(sample("budget.xlsx")).unwrap();
    let book = office_engine::view_of("budget.xlsx", &bytes, Limits::for_memory(0)).unwrap();
    assert!(book.writing().is_none() && book.spot(0, 9.0, 9.0).is_none() && book.styles().is_empty());
    assert!(book.marks(0.0, 999.0).is_empty() && book.selected_text().is_empty());
}

#[test]
fn a_composed_word_is_in_the_page_and_underlined_while_it_is_typed() {
    let mut desk = Desk::at_end_of("one two", "one");
    desk.key(written("", " ", 0, 0));
    desk.compose("new");
    assert_eq!(desk.text(), "one new two");
    let writing = desk.view.writing().unwrap();
    let underlined = writing.composed[0];
    assert_eq!(writing.composed.len(), 1);
    assert_eq!(underlined, word(&desk.view, "new"));
    assert!((underlined.right() - writing.caret.x).abs() < 0.01);
    desk.key(written("", "new", 0, 0));
    assert!(desk.view.writing().unwrap().composed.is_empty());
    assert_eq!(desk.text(), "one new two");
}

#[test]
fn a_suggestion_replaces_the_composed_word() {
    let mut desk = Desk::at_end_of("a b", "a");
    desk.compose("helo");
    desk.key(written("", "hello", 0, 0));
    assert_eq!(desk.text(), "ahello b");
}

#[test]
fn punctuation_takes_back_the_space_after_a_suggestion() {
    let mut desk = Desk::at_end_of("hello", "hello");
    desk.key(written("", " ", 0, 0));
    desk.key(written("", ", ", -1, 1));
    desk.key(written("", "you", 0, 0));
    assert_eq!(desk.text(), "hello, you");
}

#[test]
fn backspacing_into_a_word_composes_it_again() {
    let mut desk = Desk::at_end_of("say hello now", "hello");
    desk.key(Input::Backspace);
    desk.key(written("hell", "", -4, 4));
    assert_eq!(desk.text(), "say hell now");
    assert_eq!(desk.view.writing().unwrap().composed, [word(&desk.view, "hell")]);
    desk.key(written("hel", "", 0, 0));
    desk.key(written("", "helm", 0, 0));
    assert_eq!(desk.text(), "say helm now");
}

#[test]
fn nothing_is_corrected_behind_the_keyboards_back() {
    let mut desk = Desk::with_text("");
    for text in ["teh ", "\"", "i ", "-- ", "a. ", "b"] {
        desk.key(written("", text, 0, 0));
    }
    assert_eq!(desk.text(), "teh \"i -- a. b");
}

#[test]
fn moving_the_caret_with_the_keyboard_keeps_the_composed_word() {
    let mut desk = Desk::at_end_of("one two", "one");
    desk.compose("s");
    let place = |caret| {
        Input::Written(Written {
            composed: "s".to_owned(),
            caret: Some(caret),
            ..Written::default()
        })
    };
    for (to, text) in [(7, "one twos"), (0, "sone two")] {
        desk.key(place(to));
        assert_eq!(desk.text(), text);
        assert_eq!(desk.view.writing().unwrap().composed.len(), 1);
        assert_eq!(paragraph_of(&desk.view).caret, usize::try_from(to).unwrap() + 1);
    }
}

#[test]
fn any_other_step_ends_the_composed_word() {
    for step in [
        TextStep::Drop,
        TextStep::Cut(String::new()),
        TextStep::Paste(String::new()),
        TextStep::Format(Format::Bold),
        TextStep::Edit(Edit::Enter),
    ] {
        let mut desk = Desk::at_end_of("one two", "two");
        desk.compose("s");
        desk.run(step);
        assert!(desk.view.writing().unwrap().composed.is_empty());
        assert!(desk.refused.is_empty());
    }
    let mut desk = Desk::at_end_of("one two", "two");
    desk.compose("s");
    desk.undo();
    assert!(desk.view.writing().unwrap().composed.is_empty());
}

#[test]
fn typing_replaces_a_selection() {
    let mut desk = Desk::with_text("one two three");
    desk.hold("two");
    assert_eq!((desk.typing.anchor(), desk.typing.caret()), (4, 7));
    let writing = desk.view.writing().unwrap();
    assert!(writing.selecting && writing.start.x < writing.end.x);
    desk.compose("six");
    assert_eq!(desk.text(), "one six three");
    desk.undo();
    assert_eq!(desk.text(), "one two three");
    assert_eq!(desk.view.selected_text(), "two");
}

#[test]
fn an_empty_replacement_over_a_selection_deletes_it() {
    let mut desk = Desk::with_text("one two three");
    desk.hold("two");
    let empty = Edit::Replace {
        back: 0,
        ahead: 0,
        text: String::new(),
        composed: 0,
    };
    desk.run(TextStep::Edit(empty.clone()));
    assert_eq!(desk.text(), "one  three");
    let shown = desk.view.revision;
    desk.run(TextStep::Edit(empty));
    assert_eq!(desk.view.revision, shown);
}

#[test]
fn typing_over_a_selection_into_the_next_paragraph_keeps_the_word_going() {
    let mut desk = Desk::with_text("one two\nthree four");
    desk.select("two", "three");
    assert_eq!(desk.view.selected_text(), "two\nthree");
    assert_eq!(
        *paragraph_of(&desk.view),
        Paragraph {
            text: "one \n".to_owned(),
            caret: 5,
            anchor: 4
        }
    );
    desk.give(written("x", "", 0, 0));
    desk.settle();
    desk.give(written("xy", "", 0, 0));
    desk.settle();
    assert_eq!(desk.text(), "one xy four");
    assert!(!desk.typing.take_lost_word());
    assert_eq!(desk.view.writing().unwrap().composed.len(), 1);
}

#[test]
fn enter_and_backspace_split_and_join() {
    let mut desk = Desk::at_end_of("one two", "one");
    desk.key(Input::Enter);
    assert_eq!(desk.text(), "one\n two");
    assert_eq!(paragraph_of(&desk.view).text, " two");
    desk.give(Input::Backspace);
    desk.give(written("x", "", 0, 0));
    desk.settle();
    assert_eq!(desk.text(), "onex two");
    assert!(!desk.typing.take_lost_word());
}

#[test]
fn backspace_takes_what_the_keyboard_counts() {
    let mut desk = Desk::at_end_of("a cafe\u{301}", "cafe\u{301}");
    desk.key(Input::Backspace);
    assert_eq!(desk.text(), "a cafe");
    desk.key(written("cafe", "", -4, 4));
    assert_eq!(desk.text(), "a cafe");
    let mut desk = Desk::with_text("");
    desk.key(written("", "a👍", 0, 0));
    assert_eq!(desk.typing.caret(), 3);
    desk.key(Input::Backspace);
    assert_eq!(desk.text(), "a");
}

#[test]
fn keys_sent_before_an_answer_arrive_in_order() {
    let mut desk = Desk::with_text("");
    for (composed, finished) in [("h", ""), ("hi", ""), ("", "hi "), ("y", ""), ("", "yo.")] {
        desk.give(written(composed, finished, 0, 0));
    }
    assert_eq!(desk.typing.text(), "hi yo.");
    desk.agree();
    assert_eq!(desk.text(), "hi yo.");
}

#[test]
fn keys_after_a_tap_wait_until_the_caret_is_there() {
    let mut desk = Desk::at_end_of("hello\nabcdef", "hello");
    let tap = TextStep::Caret(spot(&desk.view, after(&desk.view, "abcdef")));
    desk.give(command(tap));
    desk.give(written("", ", ", -1, 1));
    desk.give(written("", "you", 0, 0));
    desk.settle();
    assert_eq!(desk.text(), "hello\nabcdef, you");
}

#[test]
fn keys_after_undo_wait_for_it() {
    let mut desk = Desk::at_end_of("alpha beta", "beta");
    desk.key(written("", " gamma", 0, 0));
    desk.give(Input::Command(Change::Undo));
    desk.give(written("", "!", 0, 0));
    desk.settle();
    assert_eq!(desk.text(), "alpha beta!");
}

#[test]
fn a_held_word_stays_marked_in_both_directions() {
    let mut desk = Desk::with_text("one two three");
    let (first, last) = (before(&desk.view, "one"), after(&desk.view, "three"));
    desk.hold("two");
    desk.run(TextStep::Stretch(spot(&desk.view, first)));
    assert_eq!(desk.view.selected_text(), "one two");
    desk.run(TextStep::Stretch(spot(&desk.view, last)));
    assert_eq!(desk.view.selected_text(), "two three");
    let inside = middle(&word(&desk.view, "two"));
    desk.run(TextStep::Stretch(spot(&desk.view, inside)));
    assert_eq!(desk.view.selected_text(), "two");
    desk.run(TextStep::Drop);
    desk.run(TextStep::Stretch(spot(&desk.view, first)));
    assert_eq!(desk.view.selected_text(), "two");
}

#[test]
fn a_dragged_handle_stays_with_the_finger_when_it_passes_the_other() {
    let mut desk = Desk::with_text("one two three");
    let (first, last) = (before(&desk.view, "one"), after(&desk.view, "three"));
    desk.hold("two");
    desk.run(TextStep::Grab { end: true });
    desk.drag(last);
    assert_eq!(desk.view.selected_text(), "two three");
    desk.drag(first);
    assert_eq!(desk.view.selected_text(), "one ");
    let writing = desk.view.writing().unwrap();
    assert_eq!(writing.caret, writing.start);
    desk.drag(before(&desk.view, "two"));
    assert_eq!(desk.view.selected_text(), "one ");
    desk.run(TextStep::Drop);
    desk.hold("two");
    desk.run(TextStep::Grab { end: false });
    desk.drag(last);
    assert_eq!(desk.view.selected_text(), " three");
    desk.run(TextStep::Drop);
    desk.drag(first);
    assert_eq!(desk.view.selected_text(), " three");
}

#[test]
fn a_dragged_caret_moves_without_selecting() {
    let mut desk = Desk::at_end_of("one two three", "one");
    desk.run(TextStep::Grab { end: true });
    desk.drag(after(&desk.view, "two"));
    assert!(!desk.view.writing().unwrap().selecting);
    assert_eq!(paragraph_of(&desk.view).caret, 7);
}

#[test]
fn drags_that_wait_together_are_all_answered_and_end_at_the_last() {
    let mut desk = Desk::with_text("one two three");
    desk.hold("one");
    desk.run(TextStep::Grab { end: true });
    for name in ["two", "three", "one", "three", "two"].repeat(4) {
        let step = TextStep::Drag(spot(&desk.view, after(&desk.view, name)));
        desk.send(vec![Step::Command(Change::Text(step))]);
    }
    while desk.answered < desk.sent {
        let before = desk.answered;
        desk.listen();
        assert!(desk.answered <= before + 1);
    }
    assert_eq!(desk.view.selected_text(), "one two");
}

#[test]
fn typing_is_one_undo_step_and_each_backspace_another() {
    let mut desk = Desk::with_text("");
    for text in ["the", "new", "deck", "holds"] {
        desk.compose(text);
        desk.key(written("", &format!("{text} "), 0, 0));
    }
    desk.key(Input::Backspace);
    desk.key(Input::Backspace);
    desk.key(written("hold", "", -4, 4));
    desk.key(written("", "hold.", 0, 0));
    assert_eq!(desk.text(), "the new deck hold.");
    assert_eq!(
        desk.undo_all(),
        [
            "the new deck hold",
            "the new deck holds",
            "the new deck holds ",
            ""
        ]
    );
}

#[test]
fn a_composed_word_that_shrinks_stays_in_the_same_undo_step() {
    let mut desk = Desk::with_text("");
    desk.compose("helo");
    desk.key(written("hel", "", 0, 0));
    desk.key(written("hell", "", 0, 0));
    desk.key(written("", "hello", 0, 0));
    assert_eq!(desk.text(), "hello");
    assert_eq!(desk.undo_all(), [""]);
    desk.compose("no");
    desk.key(written("", "", 0, 0));
    desk.key(written("", "yes", 0, 0));
    assert_eq!(desk.text(), "yes");
    assert_eq!(desk.undo_all(), [""]);
}

#[test]
fn typing_in_two_places_is_two_undo_steps() {
    let mut desk = Desk::at_end_of("one two", "two");
    desk.compose("s");
    desk.tap_after("one");
    desk.compose("s");
    assert_eq!(desk.text(), "ones twos");
    assert_eq!(desk.undo_all(), ["one twos", "one two"]);
}

#[test]
fn undoing_a_replaced_word_leaves_a_caret_and_no_selection() {
    let mut desk = Desk::at_end_of("say teh now", "teh");
    desk.key(written("", "the", -3, 3));
    assert_eq!(desk.text(), "say the now");
    desk.undo();
    assert_eq!(desk.text(), "say teh now");
    assert!(!desk.view.writing().unwrap().selecting);
    desk.key(Input::Backspace);
    desk.undo();
    assert_eq!(desk.text(), "say teh now");
    assert!(!desk.view.writing().unwrap().selecting);
    assert_eq!(paragraph_of(&desk.view).caret, 7);
}

fn typed_after_a_late_tap(mut desk: Desk, tapped: &str, inputs: Vec<Input<Change>>) -> String {
    let late = spot(&desk.view, after(&desk.view, tapped));
    for input in inputs {
        desk.give(input);
    }
    desk.settle();
    desk.run(TextStep::Caret(late));
    desk.key(written("", "#", 0, 0));
    assert!(desk.refused.is_empty());
    desk.text()
}

#[test]
fn a_tap_on_an_older_view_finds_the_words_that_were_there() {
    let text = "aaa aaa bb\nnext here now\nlast";
    let typed = || vec![written("", "aa", 0, 0)];
    let tapped = |word: &str, inputs| typed_after_a_late_tap(Desk::at_end_of(text, "next"), word, inputs);
    assert_eq!(tapped("bb", typed()), "aaa aaa bb#\nnextaa here now\nlast");
    assert_eq!(tapped("here", typed()), "aaa aaa bb\nnextaa here# now\nlast");
    assert_eq!(tapped("last", typed()), "aaa aaa bb\nnextaa here now\nlast#");
    let enter = || vec![Input::Enter, written("", "new", 0, 0)];
    assert_eq!(tapped("bb", enter()), "aaa aaa bb#\nnext\nnew here now\nlast");
    assert_eq!(tapped("here", enter()), "aaa aaa bb\nnext\nnew here# now\nlast");
    assert_eq!(tapped("last", enter()), "aaa aaa bb\nnext\nnew here now\nlast#");
    assert_eq!(
        tapped("here", vec![Input::Backspace, Input::Backspace]),
        "aaa aaa bb\nne here# now\nlast"
    );
}

#[test]
fn a_tap_on_a_view_from_before_a_join_finds_the_same_words() {
    let tapped = |word: &str| {
        let mut desk = Desk::with_text("first line\nnext here\nlast");
        desk.tap(before(&desk.view, "next"));
        typed_after_a_late_tap(desk, word, vec![Input::Backspace])
    };
    assert_eq!(tapped("first"), "first# linenext here\nlast");
    assert_eq!(tapped("here"), "first linenext here#\nlast");
    assert_eq!(tapped("last"), "first linenext here\nlast#");
}

#[test]
fn a_tap_on_a_view_from_before_a_selection_was_typed_over_still_lands() {
    let tapped = |word: &str| {
        let mut desk = Desk::with_text("one two\nthree\nfour five\nsix");
        desk.select("two", "four");
        typed_after_a_late_tap(desk, word, vec![written("", "x", 0, 0)])
    };
    assert_eq!(tapped("one"), "one# x five\nsix");
    assert_eq!(tapped("three"), "one x# five\nsix");
    assert_eq!(tapped("five"), "one x five#\nsix");
    assert_eq!(tapped("six"), "one x five\nsix#");
}

#[test]
fn equal_letters_around_the_caret_dont_mislead_a_late_tap() {
    let mut desk = Desk::with_text("aaaa");
    desk.key(written("", "", 0, 0));
    let line = word(&desk.view, "aaaa");
    let letter = |count: f64| (line.x + line.width * count / 4.0, middle(&line).1);
    desk.tap(letter(1.0));
    let (left, right) = (spot(&desk.view, letter(0.0)), spot(&desk.view, letter(2.0)));
    desk.key(written("", "aa", 0, 0));
    desk.run(TextStep::Caret(right));
    assert_eq!(paragraph_of(&desk.view).caret, 4);
    desk.run(TextStep::Caret(left));
    assert_eq!(paragraph_of(&desk.view).caret, 0);
}

fn table() -> Desk {
    let mut commands = vec![
        ("select.text", json!({"text": "above"})),
        ("caret.right", json!({})),
        ("insert.table", json!({"rows": 2, "cols": 2})),
    ];
    for cell in ["north", "peas", "south", "beans"] {
        commands.push(("text.insert", json!({"text": cell})));
        commands.push(("text.tab", json!({})));
    }
    commands.pop();
    Desk::with_document(&made("above\nbelow", &commands))
}

#[test]
fn a_late_tap_finds_its_table_cell_after_edits_there_and_above() {
    let tapped = |start: &str, word: &str, inputs| {
        let mut desk = table();
        desk.tap_after(start);
        typed_after_a_late_tap(desk, word, inputs)
    };
    let enter = || vec![Input::Enter, written("", "x", 0, 0)];
    let typed = || vec![written("", "s", 0, 0)];
    let whole = tapped("above", "beans", enter());
    assert!(
        whole.starts_with("above\nx\n") && whole.contains("beans#"),
        "{whole}"
    );
    let whole = tapped("north", "north", enter());
    assert!(whole.contains("north x#"), "{whole}");
    let whole = tapped("north", "peas", typed());
    assert!(whole.contains("norths") && whole.contains("peas#"), "{whole}");
    let whole = tapped("beans", "below", enter());
    assert!(whole.contains("beans x") && whole.contains("below#"), "{whole}");
}

#[test]
fn a_tap_on_words_that_are_gone_lands_near_them() {
    let mut desk = table();
    let late: Vec<Spot> = ["above", "peas", "beans", "below"]
        .iter()
        .map(|name| spot(&desk.view, after(&desk.view, name)))
        .collect();
    desk.select("above", "below");
    desk.run(TextStep::Cut(String::new()));
    assert_eq!(desk.text(), "");
    for spot in late {
        desk.run(TextStep::Word(spot.clone()));
        desk.run(TextStep::Stretch(spot.clone()));
        desk.run(TextStep::Caret(spot));
        desk.key(written("", "x", 0, 0));
    }
    assert_eq!(desk.text(), "xxxx");
}

#[test]
fn a_selection_across_table_cells_can_be_deleted_and_undone() {
    let mut desk = table();
    let whole = desk.text();
    desk.select("north", "beans");
    assert_eq!(desk.view.selected_text(), "north\npeas\nsouth\nbeans");
    desk.run(TextStep::Cut(String::new()));
    let left = desk.text();
    assert!(left.starts_with("above") && left.ends_with("below"), "{left}");
    assert!(!left.contains("peas"), "{left}");
    desk.key(written("", "x", 0, 0));
    desk.undo();
    desk.undo();
    assert_eq!(desk.text(), whole);
}

#[test]
fn moving_the_caret_or_selecting_draws_nothing_new() {
    let mut desk = Desk::at_end_of("one two three", "two");
    desk.compose("x");
    let shown = desk.view.revision;
    desk.tap_after("one");
    desk.hold("three");
    desk.run(TextStep::Grab { end: false });
    desk.drag(before(&desk.view, "one"));
    desk.run(TextStep::Drop);
    desk.run(TextStep::Cut(String::new()));
    assert_eq!(desk.view.revision, shown + 1);
    desk.compose("x");
    assert_eq!(desk.view.revision, shown + 2);
}

#[test]
fn letters_and_paragraphs_can_be_formatted_and_the_look_tells() {
    let mut desk = Desk::with_text("one two\nthree");
    assert_eq!(look(&desk.view).align, Some(Align::Left));
    assert_eq!(look(&desk.view).color, "");
    desk.hold("two");
    desk.format(Format::Bold);
    desk.format(Format::Italic);
    desk.format(Format::Underline);
    desk.format(Format::Color("#C00000".to_owned()));
    desk.format(Format::Size(20.0));
    desk.format(Format::Font("Carlito".to_owned()));
    desk.format(Format::Align(Align::Center));
    let changed = look(&desk.view).clone();
    assert!(changed.bold && changed.italic && changed.underline && !changed.bullets);
    assert_eq!((changed.color.as_str(), changed.size), ("#c00000", 20.0));
    assert_eq!(
        (changed.font.as_str(), changed.align),
        ("Carlito", Some(Align::Center))
    );
    assert_eq!(desk.view.selected_text(), "two");
    desk.select("one", "three");
    let mixed = look(&desk.view);
    assert!(!mixed.bold && !mixed.italic && !mixed.underline);
    assert_eq!((mixed.size, mixed.font.as_str(), mixed.align), (0.0, "", None));
    assert_eq!(mixed.style, "Normal");
    desk.format(Format::Bold);
    desk.format(Format::Color(String::new()));
    assert!(look(&desk.view).bold);
    assert_eq!(look(&desk.view).color, "");
    desk.format(Format::Bold);
    assert!(!look(&desk.view).bold);
    desk.hold("three");
    assert!(!look(&desk.view).bold);
    for align in [Align::Right, Align::Justify, Align::Left] {
        desk.format(Format::Align(align));
        assert_eq!(look(&desk.view).align, Some(align));
    }
}

#[test]
fn a_mixed_selection_becomes_bold_as_a_whole_first() {
    let mut desk = Desk::with_text("one two");
    desk.hold("one");
    desk.format(Format::Bold);
    desk.select("one", "two");
    assert!(!look(&desk.view).bold);
    desk.format(Format::Bold);
    assert!(look(&desk.view).bold);
}

#[test]
fn a_format_chosen_at_the_caret_goes_to_what_is_typed_there_only() {
    let mut desk = Desk::at_end_of("one two", "two");
    desk.format(Format::Bold);
    assert!(look(&desk.view).bold);
    desk.compose("teh");
    desk.key(written("", "the", 0, 0));
    assert!(look(&desk.view).bold);
    desk.tap_after("one");
    assert!(!look(&desk.view).bold);
    desk.format(Format::Bold);
    assert!(look(&desk.view).bold);
    desk.tap(before(&desk.view, "one"));
    assert!(!look(&desk.view).bold);
    desk.tap_after("one");
    desk.format(Format::Bold);
    desk.hold("one");
    assert!(!look(&desk.view).bold);
    desk.key(written("", "1", 0, 0));
    assert!(!look(&desk.view).bold);
}

#[test]
fn bullets_come_and_go_and_are_told() {
    let mut desk = Desk::with_text("one\ntwo\nthree");
    desk.select("one", "two");
    desk.format(Format::Bullets);
    assert!(look(&desk.view).bullets);
    desk.select("two", "three");
    assert!(!look(&desk.view).bullets);
    desk.format(Format::Bullets);
    assert!(look(&desk.view).bullets);
    desk.format(Format::Bullets);
    assert!(!look(&desk.view).bullets);
    let mut letter = Desk::open(sample("letter.docx"));
    letter.tap_after("Radishes");
    assert!(look(&letter.view).bullets);
}

#[test]
fn a_style_from_the_list_can_be_given_to_a_paragraph() {
    let mut desk = Desk::open(sample("letter.docx"));
    let styles = desk.view.styles();
    let names: Vec<&str> = styles.iter().map(|(_, look)| look.style.as_str()).collect();
    assert!(names.len() < 40 && names[0] == "Normal", "{names:?}");
    assert!(
        names.contains(&look(&desk.view).style.as_str()),
        "{names:?} {:?}",
        look(&desk.view)
    );
    let (id, shown) = styles.iter().find(|(id, _)| id == "Heading2").unwrap().clone();
    let name = shown.style;
    desk.tap_after("Radishes");
    assert_ne!(look(&desk.view).style, name);
    desk.format(Format::Style(id));
    assert_eq!(look(&desk.view).style, name);
    desk.select("Radishes", "Spinach");
    assert_eq!(look(&desk.view).style, "");
    desk.run(TextStep::Format(Format::Style("no such style".to_owned())));
    assert_eq!(desk.refused, [desk.sent]);
}

#[test]
fn the_list_of_styles_tells_how_each_one_looks() {
    let desk = Desk::open(sample("letter.docx"));
    let styles = desk.view.styles();
    let look = |wanted: &str| styles.iter().find(|(id, _)| id == wanted).unwrap().1.clone();
    let (normal, heading) = (look("Normal"), look("Heading1"));
    assert_eq!((normal.bold, normal.size > 0.0), (false, true), "{normal:?}");
    assert!(heading.bold && heading.size > normal.size, "{heading:?}");
    assert!(!heading.font.is_empty(), "{heading:?}");
}

#[test]
fn pasted_paragraphs_are_one_undo_step_and_nothing_is_added() {
    let mut desk = Desk::at_end_of("one. two", "one");
    desk.run(TextStep::Paste("\nnew\r\nlines".to_owned()));
    assert_eq!(desk.text(), "one\nnew\nlines. two");
    assert_eq!(desk.undo_all(), ["one. two"]);
    let mut desk = Desk::with_text("www.\nend");
    desk.hold("end");
    desk.run(TextStep::Paste("one".to_owned()));
    assert_eq!(desk.text(), "www.\none");
    desk.tap_after("www");
    desk.key(written("", ".a.", 0, 0));
    desk.run(TextStep::Paste("jolla".to_owned()));
    assert_eq!(desk.text(), "www.a.jolla.\none");
}

#[test]
fn erasing_needs_a_selection() {
    let mut desk = Desk::at_end_of("one two", "one");
    desk.run(TextStep::Cut(String::new()));
    assert_eq!(desk.text(), "one two");
    desk.hold("two");
    desk.run(TextStep::Cut(String::new()));
    assert_eq!(desk.text(), "one ");
}

#[test]
fn only_the_marks_between_two_heights_are_given() {
    let lines: Vec<String> = (0..40).map(|line| format!("line{line}")).collect();
    let mut desk = Desk::with_text(&lines.join("\n"));
    assert!(desk.view.marks(0.0, f64::MAX).is_empty());
    desk.select("line0", "line39");
    let all = desk.view.marks(0.0, f64::MAX);
    assert_eq!(all.len(), 40);
    let (from, to) = (all[10].y + 1.0, all[19].y + 1.0);
    assert_eq!(desk.view.marks(from, to), all[10..20]);
    assert_eq!(desk.view.selected_text(), lines.join("\n"));
}

#[test]
fn every_place_in_a_letter_can_be_tapped_held_and_typed_at() {
    let mut desk = Desk::open(sample("letter.docx"));
    let whole = desk.text();
    let (width, height) = desk.view.page_size(0);
    for row in 0..numbers::whole(height / 45.0) {
        for column in 0..4 {
            let at = (width * f64::from(column) / 3.0, real(row) * 45.0);
            desk.tap(at);
            desk.key(written("x", "", 0, 0));
            desk.key(written("", "xy", 0, 0));
            desk.undo();
            desk.run(TextStep::Word(spot(&desk.view, at)));
            desk.run(TextStep::Stretch(spot(&desk.view, (width / 2.0, height / 2.0))));
            drop(desk.view.marks(0.0, height));
            drop(desk.view.selected_text());
        }
    }
    desk.run(TextStep::Drop);
    assert_eq!(desk.text(), whole);
    assert!(!desk.view.can_undo);
}

#[test]
fn a_picture_can_be_selected_deleted_and_brought_back() {
    let mut desk = Desk::open(sample("letter.docx"));
    let pictures = |document: &Document| document.media.len();
    let before = pictures(&desk.saved());
    assert!(before > 0);
    desk.select("East", "Reminder");
    assert!(!desk.view.selected_text().contains('\u{fffc}'));
    desk.run(TextStep::Cut(String::new()));
    desk.key(written("", "x", 0, 0));
    drop(desk.view.paint(0, 1.0, Tile { column: 0, row: 0 }));
    desk.undo();
    desk.undo();
    assert_eq!(pictures(&desk.saved()), before);
}

#[test]
fn a_text_box_is_written_in_where_it_is_tapped() {
    let document = made(
        "first\nand a line that goes on beside the box",
        &[
            ("insert.textBox", json!({"text": "remark"})),
            ("arrange.wrap", json!({"wrap": "square"})),
        ],
    );
    let mut desk = Desk::with_document(&document);
    let late = spot(&desk.view, after(&desk.view, "beside"));
    desk.tap_after("remark");
    desk.compose("s");
    assert_eq!(paragraph_of(&desk.view).text, "remarks");
    assert!(!desk.text().contains("remarks"));
    desk.hold("beside");
    desk.run(TextStep::Grab { end: true });
    desk.drag(after(&desk.view, "remarks"));
    assert_eq!(desk.view.selected_text(), "beside");
    desk.run(TextStep::Drop);
    desk.hold("beside");
    desk.run(TextStep::Stretch(spot(&desk.view, after(&desk.view, "remarks"))));
    assert_eq!(desk.view.selected_text(), "beside");
    desk.run(TextStep::Caret(late));
    desk.compose("x");
    assert!(desk.text().contains("besidex the"));
}

#[test]
fn a_passage_taken_past_its_text_or_note_reaches_as_far_as_that_goes() {
    let mut desk = Desk::open(sample("notes.docx"));
    let top = middle(&word(&desk.view, "The"));
    let bottom = (120.0, desk.view.page_size(0).1 - 44.0);
    for (held, end, past) in [(top, true, bottom), (bottom, false, (20.0, 40.0))] {
        desk.run(TextStep::Word(spot(&desk.view, held)));
        let word = desk.view.selected_text();
        assert!(!word.is_empty());
        for grabbed in [false, true] {
            if grabbed {
                desk.run(TextStep::Grab { end });
                desk.run(TextStep::Drag(desk.view.reach(0, held.0, held.1).unwrap()));
            }
            let there = desk.view.reach(0, past.0, past.1).unwrap();
            desk.run(if grabbed {
                TextStep::Drag(there)
            } else {
                TextStep::Stretch(there)
            });
            let passage = desk.view.selected_text();
            assert!(passage.len() > word.len(), "{passage}");
            assert!(
                if end {
                    passage.starts_with(&word)
                } else {
                    passage.ends_with(&word)
                },
                "{passage}"
            );
        }
        desk.run(TextStep::Drop);
        desk.run(TextStep::Caret(desk.view.reach(0, past.0, past.1).unwrap()));
        assert_eq!(desk.view.selected_text(), "");
    }
    desk.tap(bottom);
    let note = paragraph_of(&desk.view).text.clone();
    desk.run(TextStep::Drag(desk.view.reach(0, top.0, top.1).unwrap()));
    assert_eq!(paragraph_of(&desk.view).text, note);
    desk.run(TextStep::Grab { end: true });
    desk.run(TextStep::Drag(desk.view.reach(0, top.0, top.1).unwrap()));
    assert_ne!(paragraph_of(&desk.view).text, note);
}

#[test]
fn a_floating_box_isnt_taken_for_a_letter_of_the_text_it_hangs_on() {
    let document = made(
        "start\nbody text",
        &[
            ("select.text", json!({"text": "body"})),
            ("caret.left", json!({})),
            ("insert.textBox", json!({"text": "remark"})),
            ("arrange.wrap", json!({"wrap": "square"})),
        ],
    );
    let mut desk = Desk::with_document(&document);
    let first = word(&desk.view, "body");
    let gap = (first.x - 5.0, middle(&first).1);
    desk.run(TextStep::Word(spot(&desk.view, gap)));
    assert_eq!(desk.view.selected_text(), "body");
    desk.compose("new");
    assert_eq!(desk.text().replace('\u{fffc}', ""), "start\nnew text");
    for _ in 0..4 {
        desk.give(Input::Backspace);
        desk.settle();
    }
    assert_eq!(desk.text().replace('\u{fffc}', ""), "start text");
    desk.tap_after("remark");
}

#[test]
fn words_typed_beside_a_note_mark_leave_the_note() {
    let document = made("body text", &[("references.footnote", json!({"text": "remark"}))]);
    let notes = |document: &Document| -> Vec<String> {
        let parts = document.parts.keys();
        parts.map(|id| document.plain_text(StoryRef::Part(*id))).collect()
    };
    let mut desk = Desk::with_document(&document);
    desk.compose("a");
    desk.tap_after("text");
    desk.compose("s");
    let saved = desk.saved();
    assert!(saved.plain_text(StoryRef::Body).ends_with("body texts"));
    assert!(notes(&saved).iter().any(|note| note.contains("remark")));
}

#[test]
fn a_protected_document_refuses_and_stays_as_it_was() {
    let document = made("one two", &[("review.restrict", json!({"mode": "readOnly"}))]);
    let mut desk = Desk::with_document(&document);
    desk.tap_after("two");
    assert!(desk.view.fixed);
    for input in [
        written("", "s", 0, 0),
        Input::Backspace,
        Input::Enter,
        written("", "too", -3, 3),
        command(TextStep::Paste("s".to_owned())),
        command(TextStep::Format(Format::Bold)),
    ] {
        desk.give(input);
        desk.settle();
        assert_eq!(desk.refused, [desk.sent]);
        desk.refused.clear();
        assert_eq!(paragraph_of(&desk.view).text, "one two");
        assert!(!desk.view.can_undo && !desk.view.writing().unwrap().selecting);
        assert_eq!((desk.typing.text().as_str(), desk.typing.caret()), ("one two", 7));
    }
}

#[test]
fn a_word_can_be_composed_and_corrected_while_changes_are_tracked() {
    let document = made("one two", &[("review.trackChanges", json!({"value": true}))]);
    let mut desk = Desk::with_document(&document);
    assert!(!desk.view.fixed);
    desk.tap_after("two");
    desk.key(written("", " ", 0, 0));
    desk.compose("helo");
    desk.key(written("", "hello", 0, 0));
    assert_eq!(desk.text(), "one two hello");
    desk.hold("one");
    desk.run(TextStep::Cut(String::new()));
    assert_eq!(paragraph_of(&desk.view).text, "one two hello");
    assert_eq!(desk.undo_all().len(), 2);
}

#[test]
fn a_tracked_change_names_the_app_as_its_author() {
    let document = made("one two", &[("review.trackChanges", json!({"value": true}))]);
    let mut desk = Desk::with_document(&document);
    desk.tap_after("two");
    desk.key(written("", " three", 0, 0));
    let saved = desk.saved();
    let authors: Vec<&str> = saved
        .revisions
        .iter()
        .map(|change| change.author.as_str())
        .collect();
    assert_eq!(authors, ["Alcedo"]);
}

#[test]
fn a_picture_that_was_cut_comes_back_when_pasted() {
    let mut desk = Desk::open(sample("letter.docx"));
    let shown = |document: &Document| {
        let objects = document.body.iter().filter_map(|block| block.as_para());
        objects
            .map(|paragraph| paragraph.text.matches('\u{fffc}').count())
            .sum::<usize>()
    };
    let before = shown(&desk.saved());
    assert!(before > 0);
    desk.select("frost", "swallows");
    let text = desk.view.selected_text();
    desk.run(TextStep::Cut(text.clone()));
    assert!(shown(&desk.saved()) < before);
    desk.run(TextStep::Paste(text.clone()));
    assert_eq!(shown(&desk.saved()), before);
    desk.undo();
    desk.run(TextStep::Paste(format!("{text}!")));
    assert!(shown(&desk.saved()) < before);
}

#[test]
fn copied_words_keep_their_look_when_pasted() {
    let mut desk = Desk::with_text("one two");
    desk.hold("one");
    desk.format(Format::Bold);
    desk.run(TextStep::Copy("one".to_owned()));
    desk.tap_after("two");
    desk.run(TextStep::Paste("one".to_owned()));
    assert!(look(&desk.view).bold);
    desk.run(TextStep::Paste("uno".to_owned()));
    assert_eq!(desk.text().matches("uno").count(), 1);
}

#[test]
fn highlight_and_clearing_show_in_the_look() {
    let mut desk = Desk::with_text("one two");
    desk.hold("two");
    desk.format(Format::Highlight("#ffff00".to_owned()));
    assert_eq!(look(&desk.view).highlight, "#ffff00");
    desk.format(Format::Highlight(String::new()));
    assert_eq!(look(&desk.view).highlight, "");
    desk.format(Format::Highlight("#000080".to_owned()));
    desk.format(Format::Bold);
    assert_eq!(look(&desk.view).highlight, "#000080");
    desk.format(Format::Clear);
    assert_eq!(look(&desk.view).highlight, "");
    assert!(!look(&desk.view).bold);
    assert_eq!(desk.view.selected_text(), "two");
}

#[test]
fn rows_are_added_and_deleted_only_in_a_table() {
    let mut desk = Desk::open(sample("letter.docx"));
    let rows = |document: &Document| {
        let tables = document.body.iter().filter_map(|block| block.as_table());
        tables.map(|table| table.rows.len()).sum::<usize>()
    };
    let before = rows(&desk.saved());
    assert!(!look(&desk.view).table);
    desk.run(TextStep::Format(Format::Row(Row::Below)));
    assert_eq!(desk.refused.len(), 1);
    desk.hold("East");
    assert!(look(&desk.view).table);
    desk.refused.clear();
    desk.format(Format::Row(Row::Above));
    desk.format(Format::Row(Row::Below));
    assert_eq!(rows(&desk.saved()), before + 2);
    desk.format(Format::Row(Row::Delete));
    assert_eq!(rows(&desk.saved()), before + 1);
}

#[test]
fn a_style_given_to_some_words_changes_their_whole_paragraph() {
    let mut desk = Desk::open(sample("letter.docx"));
    let styles = desk.view.styles();
    let (id, shown) = styles.iter().find(|(id, _)| id == "Heading2").unwrap().clone();
    let name = shown.style;
    desk.select("Radishes", "between");
    let (words, before) = (desk.view.selected_text(), look(&desk.view).clone());
    desk.format(Format::Style(id));
    let after = look(&desk.view).clone();
    assert_eq!(after.style, name);
    assert_eq!(desk.view.selected_text(), words);
    desk.undo();
    assert_eq!(*look(&desk.view), before);
    assert_eq!(desk.view.selected_text(), words);
    desk.give(Input::Command(Change::Redo));
    desk.settle();
    assert_eq!(*look(&desk.view), after);
}

#[test]
fn an_empty_row_can_be_deleted_at_the_caret() {
    let mut desk = Desk::open(sample("letter.docx"));
    desk.hold("East");
    desk.format(Format::Row(Row::Above));
    let writing = desk.view.writing().unwrap();
    assert!(!writing.selecting && writing.look.table);
    let with_empty_row = desk.text();
    desk.format(Format::Row(Row::Delete));
    assert_ne!(desk.text(), with_empty_row);
    assert!(desk.text().contains("East"));
}
