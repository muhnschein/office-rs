// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic_in_result_fn
)]
use deckcraft_engine::cmd::file::{open_checked, save_bytes};
use deckcraft_engine::model::text::{Paragraph, Run, RunKind, TextBody};
use deckcraft_engine::model::{PhType, Placeholder, Presentation, Shape, ShapeKind};
use deckcraft_engine::Session;
use office_core::tiles::Area;
use office_core::typing::Edit;
use office_core::Limits;
use office_engine::{
    Accepted, Align, Change, Engine, Format, Job, Locale, Look, News, OnSlide, Refusal, Request, SaveProblem,
    SlideStep, TextStep, View, Writing,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const HANG: Duration = Duration::from_mins(2);
const TITLE: Point = (85.0, 100.0);
const FIRST_LINE: Point = (85.0, 200.0);
const NOWHERE: Point = (930.0, 20.0);

type Point = (f64, f64);
type Tells = fn(&Look) -> bool;

struct Desk {
    engine: Engine,
    news: Receiver<News>,
    view: Arc<View>,
    path: PathBuf,
    sent: u64,
    _folder: tempfile::TempDir,
}

fn sample(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/documents");
    std::fs::read(folder.join(name)).unwrap()
}

fn deck_of(bytes: &[u8]) -> Presentation {
    open_checked("deck.pptx", bytes).unwrap().0
}

fn made(commands: &[(&str, Value)]) -> Vec<u8> {
    changed(commands, |_| {})
}

fn changed(commands: &[(&str, Value)], change: impl Fn(&mut Presentation)) -> Vec<u8> {
    let mut session = Session::new();
    session.execute("file.new", &json!({})).unwrap();
    for (command, params) in commands {
        session.execute(command, params).unwrap();
    }
    let mut deck = session.doc().unwrap().doc.as_ref().clone();
    change(&mut deck);
    save_bytes(&deck, "pptx").unwrap()
}

fn text_of(deck: &Presentation, page: usize) -> String {
    let texts = deck.slides[page]
        .shapes
        .iter()
        .filter_map(|shape| shape.text.as_ref());
    texts.map(TextBody::text).collect::<Vec<_>>().join("|")
}

fn middle(area: &Area) -> Point {
    (area.x + area.width / 2.0, area.y + area.height / 2.0)
}

fn typed(text: &str) -> TextStep {
    TextStep::Edit(Edit::Replace {
        back: 0,
        ahead: 0,
        text: text.to_owned(),
        composed: 0,
    })
}

impl Desk {
    fn open(name: &str) -> Self {
        Self::with(&sample(name), Limits::for_memory(0))
    }

    fn with(bytes: &[u8], limits: Limits) -> Self {
        Self::named("deck.pptx", bytes, limits)
    }

    fn named(name: &str, bytes: &[u8], limits: Limits) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        let (tell, news) = channel();
        let request = Request {
            path: path.clone(),
            width: 400.0,
            limits,
            on_start: || {},
            heap_used: || 0,
            heap_taken_here: || 0,
            locale: Locale::default(),
            drafting: None,
        };
        let engine = Engine::open(request, move |event| tell.send(event).unwrap_or_default()).unwrap();
        let News::Shown(view) = news.recv_timeout(HANG).unwrap() else {
            panic!("a deck opens");
        };
        Self {
            engine,
            news,
            view,
            path,
            sent: 0,
            _folder: folder,
        }
    }

    fn ask(&mut self, change: Change) -> Result<(), Refusal> {
        self.sent += 1;
        assert!(self.engine.send(Job::Step(self.sent, change)));
        loop {
            match self.news.recv_timeout(HANG) {
                Ok(News::Shown(view)) => self.view = view,
                Ok(News::Answered(step, answer)) if step == self.sent => return answer,
                _ => panic!("a step is answered"),
            }
        }
    }

    fn change(&mut self, step: SlideStep) {
        self.ask(Change::Slide(step)).unwrap();
    }

    fn step(&mut self, step: TextStep) {
        self.ask(Change::Text(step)).unwrap();
    }

    fn format(&mut self, format: Format) {
        self.step(TextStep::Format(format));
    }

    fn undo(&mut self) {
        self.ask(Change::Undo).unwrap();
    }

    fn redo(&mut self) {
        self.ask(Change::Redo).unwrap();
    }

    fn hold(&mut self, page: usize, at: Point) {
        let spot = self.view.spot(page, at.0, at.1).unwrap();
        self.step(TextStep::Word(spot));
        self.step(TextStep::Drop);
    }

    fn tap(&mut self, page: usize, at: Point) {
        let spot = self.view.spot(page, at.0, at.1).unwrap();
        self.step(TextStep::Caret(spot));
    }

    fn drag(&mut self, page: usize, at: Point) {
        let spot = self.view.spot(page, at.0, at.1).unwrap();
        self.step(TextStep::Drag(spot));
    }

    fn type_at_the_end(&mut self) {
        let (page, end) = (self.slide().page, middle(&self.writing().end));
        self.tap(page, end);
    }

    fn writing(&self) -> &Writing {
        self.view.writing().unwrap()
    }

    fn look(&self) -> &Look {
        &self.writing().look
    }

    fn slide(&self) -> &OnSlide {
        self.view.on_slide().unwrap()
    }

    fn paragraph(&self) -> (&str, usize) {
        let paragraph = &self.writing().paragraph;
        (&paragraph.text, paragraph.caret)
    }

    fn save(&mut self) -> Presentation {
        deck_of(&self.save_bytes())
    }

    fn save_bytes(&mut self) -> Vec<u8> {
        assert_eq!(self.try_save(Accepted::default()), Ok(()));
        std::fs::read(&self.path).unwrap()
    }

    fn try_save(&mut self, accepted: Accepted) -> Result<(), SaveProblem> {
        assert!(self.engine.send(Job::Save(accepted)));
        loop {
            match self.news.recv_timeout(HANG) {
                Ok(News::Shown(view)) => self.view = view,
                Ok(News::Saved(outcome)) => return outcome,
                _ => panic!("a save is answered"),
            }
        }
    }

    fn names(&self) -> Vec<&str> {
        (0..self.view.page_count())
            .map(|page| self.view.page_name(page))
            .collect()
    }

    fn shows(&self, page: usize) -> Vec<u8> {
        let tile = office_core::tiles::Tile { column: 0, row: 0 };
        self.view.paint(page, 0.25, tile).rgba
    }
}

fn signed(name: &str) -> Vec<u8> {
    const KIND: &str = "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature";
    const LINKS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
    let link = |kind: &str, target: &str| {
        format!(r#"<Relationship Id="signed" Type="{KIND}/{kind}" Target="{target}"/></Relationships>"#)
    };
    let mut parts = ZipArchive::new(Cursor::new(sample(name))).unwrap();
    let mut links = String::new();
    let mut root = parts.by_name("_rels/.rels").unwrap();
    root.read_to_string(&mut links).unwrap();
    drop(root);
    let origin = link("origin", "_xmlsignatures/origin.sigs");
    let own = link("signature", "sig1.xml");
    let mut deck = ZipWriter::new(Cursor::new(Vec::new()));
    for at in 0..parts.len() {
        let part = parts.by_index_raw(at).unwrap();
        if part.name().unwrap() != "_rels/.rels" {
            deck.raw_copy_file(part).unwrap();
        }
    }
    for (path, words) in [
        ("_rels/.rels", links.replace("</Relationships>", &origin)),
        ("_xmlsignatures/origin.sigs", String::new()),
        (
            "_xmlsignatures/_rels/origin.sigs.rels",
            format!(r#"<Relationships xmlns="{LINKS}">{own}"#),
        ),
        ("_xmlsignatures/sig1.xml", "<Signature/>".to_owned()),
    ] {
        deck.start_file(path, SimpleFileOptions::default()).unwrap();
        deck.write_all(words.as_bytes()).unwrap();
    }
    deck.finish().unwrap().into_inner()
}

#[test]
fn a_signed_deck_stays_as_it_is_until_the_loss_is_accepted() {
    let before = signed("notes.pptx");
    let mut desk = Desk::with(&before, Limits::for_memory(0));
    desk.hold(1, TITLE);
    desk.type_at_the_end();
    desk.step(typed("!"));
    let asked = desk.try_save(Accepted::default()).unwrap_err();
    let SaveProblem::Lossy(losses) = &asked else {
        panic!("the signature is asked about: {asked:?}");
    };
    assert_eq!(
        losses.iter().map(|loss| loss.kind.as_ref()).collect::<Vec<_>>(),
        ["signatures"]
    );
    assert!(std::fs::read(&desk.path).unwrap() == before && desk.view.unsaved);
    assert_eq!(desk.try_save(Accepted::default().and(asked)), Ok(()));
    let saved = deck_of(&std::fs::read(&desk.path).unwrap());
    assert!(text_of(&saved, 1).contains("The! outer jetty"));
}

#[test]
fn nothing_is_held_until_a_finger_holds_a_slide() {
    let mut desk = Desk::open("notes.pptx");
    let slide = desk.slide();
    assert_eq!((slide.held, slide.frame), (false, None));
    assert_eq!(desk.ask(Change::Slide(SlideStep::New)), Err(Refusal::default()));
    assert_eq!(desk.ask(Change::Text(typed("x"))), Err(Refusal::default()));
    assert_eq!(desk.view.page_count(), 5);
    assert!(!desk.view.unsaved);
}

#[test]
fn a_held_word_is_selected_with_its_box() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    assert_eq!(desk.view.selected_text(), "Built");
    assert_eq!(desk.paragraph(), ("Built in 1998", 5));
    let slide = desk.slide();
    assert_eq!((slide.page, slide.held), (1, true));
    let frame = slide.frame.unwrap();
    assert!((frame.x - 64.8).abs() < 0.1 && (frame.width - 792.0).abs() < 0.1);
    let marks = desk.view.marks(0.0, 540.0);
    assert_eq!(marks.len(), 1);
    let (start, end) = (desk.writing().start, desk.writing().end);
    assert!((marks[0].x - start.x).abs() < 0.1 && (marks[0].right() - end.x).abs() < 0.1);
    assert!(!desk.view.unsaved);
}

#[test]
fn a_finger_that_goes_on_selects_more() {
    let mut desk = Desk::open("notes.pptx");
    let spot = desk.view.spot(1, FIRST_LINE.0, FIRST_LINE.1).unwrap();
    desk.step(TextStep::Word(spot));
    let end = desk.writing().end;
    let below = desk.view.spot(1, end.x, end.y + 2.5 * end.height).unwrap();
    desk.step(TextStep::Stretch(below));
    assert!(desk.view.selected_text().starts_with("Built in 1998\nEast"));
    assert_eq!(desk.paragraph(), ("\n", 1));
    let left = desk.view.spot(1, 0.0, FIRST_LINE.1).unwrap();
    desk.step(TextStep::Stretch(left));
    assert_eq!(desk.view.selected_text(), "Built");
}

#[test]
fn a_handle_moves_its_end_and_keeps_the_other() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    let start = desk.writing().start;
    desk.step(TextStep::Grab { end: true });
    desk.drag(1, (800.0, FIRST_LINE.1));
    assert_eq!(desk.view.selected_text(), "Built in 1998");
    desk.drag(1, middle(&start));
    assert_eq!(desk.view.selected_text(), "Built in 1998");
    desk.step(TextStep::Drop);
    desk.drag(1, (0.0, 0.0));
    assert_eq!(desk.view.selected_text(), "Built in 1998");
    desk.step(TextStep::Grab { end: false });
    let end = desk.writing().end;
    desk.drag(1, (end.x - 12.0, end.y + end.height / 2.0));
    assert_eq!(desk.view.selected_text(), "8");
}

#[test]
fn a_selection_that_starts_behind_a_line_looks_like_its_first_letter() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    let height = desk.writing().end.height;
    desk.hold(1, (FIRST_LINE.0, FIRST_LINE.1 + 1.2 * height));
    desk.step(TextStep::Grab { end: false });
    desk.drag(1, (800.0, FIRST_LINE.1));
    desk.step(TextStep::Drop);
    desk.step(TextStep::Grab { end: true });
    desk.drag(1, (0.0, FIRST_LINE.1 + 2.4 * height));
    desk.step(TextStep::Drop);
    assert_eq!(desk.view.selected_text(), "\nEast berths closed since October\n");
    assert!(!desk.look().bold);
    desk.format(Format::Bold);
    assert!(desk.look().bold);
    desk.format(Format::Bold);
    assert!(!desk.look().bold);
}

#[test]
fn a_tap_moves_the_caret_to_another_box_and_beside_the_text_it_ends_writing() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.type_at_the_end();
    assert_eq!(desk.paragraph(), ("Built in 1998", 5));
    assert!(!desk.writing().selecting);
    desk.step(typed("!"));
    desk.tap(1, TITLE);
    assert_eq!(desk.writing().paragraph.text, "The outer jetty");
    desk.tap(1, NOWHERE);
    assert_eq!(desk.slide().frame, None);
    assert_eq!(desk.writing(), &Writing::default());
    desk.change(SlideStep::Leave);
    assert!(!desk.slide().held);
}

#[test]
fn letters_typed_in_one_go_are_undone_at_once() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.type_at_the_end();
    for letter in ["y", "a", "r", "d"] {
        desk.step(typed(letter));
    }
    assert_eq!(desk.paragraph(), ("Builtyard in 1998", 9));
    desk.step(TextStep::Edit(Edit::Enter));
    desk.step(typed("x"));
    assert_eq!(desk.paragraph(), ("x in 1998", 1));
    desk.undo();
    assert_eq!(desk.paragraph(), (" in 1998", 0));
    desk.undo();
    assert_eq!(desk.paragraph(), ("Builtyard in 1998", 9));
    desk.undo();
    assert_eq!(desk.paragraph(), ("Built in 1998", 5));
    assert!(!desk.view.can_undo && !desk.view.unsaved);
    desk.redo();
    assert_eq!(desk.paragraph(), ("Builtyard in 1998", 9));
    assert!(desk.view.can_undo && desk.view.can_redo && desk.view.unsaved);
}

#[test]
fn a_tap_between_two_words_ends_the_undo_step() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.type_at_the_end();
    desk.step(typed("a"));
    desk.tap(1, TITLE);
    desk.tap(1, (0.0, 0.0));
    desk.hold(1, FIRST_LINE);
    desk.type_at_the_end();
    desk.step(typed("b"));
    assert_eq!(desk.paragraph().0, "Builtab in 1998");
    desk.undo();
    assert_eq!(desk.paragraph().0, "Builta in 1998");
}

#[test]
fn every_backspace_is_its_own_step() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.type_at_the_end();
    let backspace = || {
        TextStep::Edit(Edit::Replace {
            back: 1,
            ahead: 0,
            text: String::new(),
            composed: 0,
        })
    };
    desk.step(backspace());
    desk.step(backspace());
    assert_eq!(desk.paragraph(), ("Bui in 1998", 3));
    desk.undo();
    assert_eq!(desk.paragraph(), ("Buil in 1998", 4));
    assert!(!desk.writing().selecting);
}

#[test]
fn a_word_being_composed_is_marked_and_stays_one_step() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.type_at_the_end();
    let compose = |back: usize, text: &str, composed: usize| {
        TextStep::Edit(Edit::Replace {
            back,
            ahead: 0,
            text: text.to_owned(),
            composed,
        })
    };
    desk.step(compose(0, " bo", 2));
    assert_eq!(desk.writing().composed.len(), 1);
    let area = desk.writing().composed[0];
    assert!((area.right() - desk.writing().caret.x).abs() < 0.1 && area.width > 5.0);
    desk.step(compose(2, "boat", 4));
    desk.step(compose(4, "boats ", 0));
    assert_eq!(desk.paragraph().0, "Built boats  in 1998");
    assert_eq!(desk.writing().composed, []);
    desk.undo();
    assert_eq!(desk.paragraph().0, "Built in 1998");
}

#[test]
fn typing_over_a_selection_brings_it_back_when_undone() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.step(typed("Made"));
    assert_eq!(desk.paragraph(), ("Made in 1998", 4));
    desk.undo();
    assert_eq!(desk.view.selected_text(), "Built");
}

#[test]
fn quotes_and_dashes_stay_as_they_were_typed() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, TITLE);
    desk.type_at_the_end();
    for letter in ["\"", "t", "e", "h", "\"", " ", "(", "c", ")", " "] {
        desk.step(typed(letter));
    }
    assert_eq!(desk.paragraph().0, "The\"teh\" (c)  outer jetty");
    desk.step(TextStep::Edit(Edit::Enter));
    for letter in ["*", " ", "a"] {
        desk.step(typed(letter));
    }
    assert_eq!(desk.paragraph().0, "* a outer jetty");
}

#[test]
fn cut_text_is_pasted_with_its_look() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, TITLE);
    assert!(desk.look().bold);
    let text = desk.view.selected_text();
    desk.step(TextStep::Cut(text.clone()));
    assert_eq!(desk.paragraph().0, " outer jetty");
    desk.step(TextStep::Cut(String::new()));
    desk.hold(1, FIRST_LINE);
    desk.type_at_the_end();
    desk.step(TextStep::Paste(text));
    assert_eq!(desk.paragraph().0, "BuiltThe in 1998");
    assert_eq!((desk.look().bold, desk.look().size), (true, 54.0));
    desk.step(TextStep::Paste("a\nb".to_owned()));
    assert_eq!(desk.paragraph(), ("b in 1998", 1));
    desk.undo();
    assert_eq!(desk.paragraph().0, "BuiltThe in 1998");
}

#[test]
fn a_word_takes_every_format_and_tells_it() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    let plain = desk.look().clone();
    assert_eq!((plain.size, plain.align), (30.0, Some(Align::Left)));
    assert_eq!(plain.color, "#22302f");
    let marked: [(Format, Tells); 9] = [
        (Format::Bold, |look| look.bold),
        (Format::Italic, |look| look.italic),
        (Format::Underline, |look| look.underline),
        (Format::Bullets, |look| look.bullets),
        (Format::Color("#cc0000".to_owned()), |look| {
            look.color == "#cc0000"
        }),
        (Format::Highlight("#ffff00".to_owned()), |look| {
            look.highlight == "#ffff00"
        }),
        (Format::Size(44.0), |look| look.size.total_cmp(&44.0).is_eq()),
        (Format::Font("Carlito".to_owned()), |look| look.font == "Carlito"),
        (Format::Align(Align::Right), |look| {
            look.align == Some(Align::Right)
        }),
    ];
    for (format, tells) in marked {
        assert!(!tells(desk.look()), "{format:?}");
        desk.format(format.clone());
        assert!(tells(desk.look()), "{format:?}");
        assert_eq!(desk.view.selected_text(), "Built");
        if matches!(
            format,
            Format::Bold | Format::Italic | Format::Underline | Format::Bullets
        ) {
            desk.format(format.clone());
            assert!(!tells(desk.look()), "{format:?} taken off");
            desk.undo();
        }
        assert!(tells(desk.look()), "{format:?} undone once");
    }
    desk.format(Format::Color(String::new()));
    desk.format(Format::Highlight(String::new()));
    assert_eq!(
        (desk.look().color.as_str(), desk.look().highlight.as_str()),
        ("#000000", "")
    );
    desk.format(Format::Clear);
    let cleared = desk.look();
    assert_eq!(
        (cleared.bold, cleared.italic, cleared.underline),
        (false, false, false)
    );
    let style = TextStep::Format(Format::Style("Normal".to_owned()));
    assert_eq!(desk.ask(Change::Text(style)), Err(Refusal::default()));
    desk.tap(1, NOWHERE);
    assert_eq!(
        desk.ask(Change::Text(TextStep::Format(Format::Bold))),
        Err(Refusal::default())
    );
}

#[test]
fn only_paragraphs_that_agree_light_a_button() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.format(Format::Bullets);
    desk.format(Format::Align(Align::Center));
    desk.step(TextStep::Grab { end: true });
    desk.drag(1, (800.0, 260.0));
    assert!(desk.view.selected_text().contains('\n'));
    assert_eq!((desk.look().bullets, desk.look().align), (false, None));
    desk.format(Format::Bullets);
    assert!(desk.look().bullets);
}

#[test]
fn a_new_slide_comes_after_the_held_one_and_takes_the_title_first() {
    let mut desk = Desk::open("talk.pptx");
    desk.hold(1, NOWHERE);
    assert_eq!(desk.slide().frame, None);
    desk.change(SlideStep::New);
    assert_eq!(
        desk.names(),
        ["Bees in the city", "What they need", "", "Where they live"]
    );
    let slide = desk.slide();
    assert_eq!((slide.page, slide.held), (2, true));
    assert_eq!(slide.blanks.len(), 1);
    assert_eq!(slide.blanks[0].kind, "text");
    desk.step(typed("Winter"));
    assert_eq!(desk.view.page_name(2), "Winter");
    let body = middle(&desk.slide().blanks[0].area);
    desk.tap(2, body);
    assert_eq!(desk.slide().blanks, []);
    desk.step(typed("Sleep"));
    desk.undo();
    desk.undo();
    assert_eq!(desk.view.page_name(2), "");
    desk.undo();
    assert_eq!((desk.view.page_count(), desk.slide().page), (3, 1));
    desk.redo();
    desk.redo();
    desk.redo();
    let saved = desk.save();
    assert_eq!(text_of(&saved, 2), "Winter|Sleep");
    assert_eq!(text_of(&saved, 1), text_of(&deck_of(&sample("talk.pptx")), 1));
}

#[test]
fn a_new_slide_after_one_without_boxes_for_text_gets_some() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, NOWHERE);
    desk.change(SlideStep::New);
    assert!(desk.slide().frame.is_some());
    desk.step(typed("Winter"));
    assert_eq!(desk.view.page_name(2), "Winter");
    assert_eq!(desk.slide().blanks.len(), 1);
}

#[test]
fn a_title_in_several_lines_names_its_slide_in_one() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, NOWHERE);
    desk.change(SlideStep::New);
    desk.step(typed("Winter"));
    desk.step(typed("\n"));
    desk.step(typed("and  spring"));
    assert_eq!(desk.view.page_name(2), "Winter and spring");
}

#[test]
fn slides_are_copied_moved_hidden_and_deleted() {
    let mut desk = Desk::open("notes.pptx");
    let first = [
        "Spring meeting",
        "The outer jetty",
        "Old prices",
        "What it costs",
        "Thank you",
    ];
    let shapes = |deck: &Presentation| -> Vec<String> {
        (0..deck.slides.len()).map(|page| text_of(deck, page)).collect()
    };
    let before = shapes(&deck_of(&sample("notes.pptx")));
    assert_eq!(desk.names(), first);
    desk.hold(1, NOWHERE);
    desk.change(SlideStep::Duplicate);
    assert_eq!((desk.slide().page, desk.slide().held), (2, true));
    assert_eq!(desk.view.page_count(), 6);
    desk.change(SlideStep::Hide);
    assert!(desk.slide().hidden && desk.view.is_hidden(2) && !desk.view.is_hidden(1));
    assert_eq!(desk.view.show_from(0), [0, 1, 4, 5]);
    desk.change(SlideStep::Move(0));
    assert_eq!((desk.slide().page, desk.slide().hidden), (0, true));
    desk.change(SlideStep::Hide);
    assert!(!desk.view.is_hidden(0));
    desk.change(SlideStep::Move(5));
    assert_eq!(desk.slide().page, 5);
    let saved = shapes(&desk.save());
    assert_eq!(saved[..5], before);
    assert_eq!(saved[5], before[1]);
    desk.change(SlideStep::Delete);
    assert_eq!((desk.view.page_count(), desk.slide().held), (5, false));
    desk.undo();
    assert_eq!((desk.view.page_count(), desk.slide().page), (6, 5));
    for _ in 0..5 {
        desk.undo();
    }
    assert!(!desk.view.can_undo);
    assert_eq!(desk.view.page_count(), first.len());
}

#[test]
fn moving_a_slide_to_its_own_place_changes_nothing() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, NOWHERE);
    desk.change(SlideStep::Move(1));
    assert!(!desk.view.can_undo && !desk.view.unsaved);
}

#[test]
fn the_only_slide_can_not_be_deleted() {
    let mut desk = Desk::with(&made(&[]), Limits::for_memory(0));
    assert_eq!(desk.view.page_count(), 1);
    desk.hold(0, NOWHERE);
    assert_eq!(
        desk.ask(Change::Slide(SlideStep::Delete)),
        Err(Refusal::default())
    );
    assert_eq!((desk.view.page_count(), desk.slide().held), (1, true));
}

#[test]
fn a_background_is_set_told_and_taken_away() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    assert_eq!(desk.slide().background, "");
    let (plain, other) = (desk.shows(1), desk.shows(0));
    desk.change(SlideStep::Background("#ffcc00".to_owned()));
    assert_eq!(desk.slide().background, "#ffcc00");
    assert_eq!(desk.view.selected_text(), "Built");
    assert_eq!(desk.shows(1)[..4], [0xFF, 0xCC, 0x00, 0xFF]);
    assert_eq!(desk.shows(0), other);
    desk.change(SlideStep::Background(String::new()));
    assert_eq!(desk.slide().background, "");
    assert_eq!(desk.shows(1), plain);
}

#[test]
fn only_the_slide_that_changed_is_drawn_again() {
    let mut desk = Desk::open("notes.pptx");
    let all = |desk: &Desk| -> Vec<u64> { (0..5).map(|page| desk.view.page_revision(page)).collect() };
    desk.hold(1, FIRST_LINE);
    let before = all(&desk);
    desk.type_at_the_end();
    desk.step(typed("x"));
    let after = all(&desk);
    let new: Vec<usize> = (0..5).filter(|page| before[*page] != after[*page]).collect();
    assert_eq!(new, [1]);
    assert_eq!(desk.slide().revision, after[1]);
    desk.change(SlideStep::Move(0));
    let moved = all(&desk);
    let new: Vec<usize> = (0..5).filter(|page| after[*page] != moved[*page]).collect();
    assert_eq!(new, [0, 1]);
}

#[test]
fn empty_boxes_are_outlined_only_on_the_held_slide() {
    let bytes = made(&[("slide.new", json!({}))]);
    let mut desk = Desk::with(&bytes, Limits::for_memory(0));
    let plain = desk.shows(1);
    assert_eq!(desk.slide().blanks, []);
    desk.hold(1, NOWHERE);
    let kinds: Vec<&str> = desk.slide().blanks.iter().map(|blank| blank.kind).collect();
    assert_eq!(kinds, ["title", "text"]);
    let bytes = made(&[("slide.new", json!({"layout": "Title Slide"}))]);
    let mut first = Desk::with(&bytes, Limits::for_memory(0));
    first.hold(1, NOWHERE);
    let kinds: Vec<&str> = first.slide().blanks.iter().map(|blank| blank.kind).collect();
    assert_eq!(kinds, ["title", "subtitle"]);
    assert_ne!(desk.shows(1), plain);
    desk.change(SlideStep::Leave);
    assert_eq!(desk.shows(1), plain);
}

#[test]
fn a_table_cell_is_written_in() {
    let table = json!({"rows": 2, "cols": 2, "rect": [100, 100, 400, 100]});
    let bytes = changed(&[("insert.table", table)], |deck| {
        let slide = Arc::make_mut(&mut deck.slides[0]);
        let table = slide.shapes.iter_mut().find_map(|shape| match &mut shape.kind {
            ShapeKind::Table(table) => Some(table),
            _ => None,
        });
        table.unwrap().cell_mut(1, 1).unwrap().text = TextBody::from_text("Boats");
    });
    let mut desk = Desk::with(&bytes, Limits::for_memory(0));
    desk.hold(0, (320.0, 175.0));
    assert_eq!(desk.view.selected_text(), "Boats");
    let frame = desk.slide().frame.unwrap();
    assert!((frame.x - 300.0).abs() < 0.5 && (frame.width - 200.0).abs() < 0.5);
    desk.step(typed("Ships"));
    desk.format(Format::Bold);
    desk.tap(0, (320.0, 125.0));
    desk.step(typed("Name"));
    let saved = desk.save();
    let cells = saved.slides[0].shapes.iter().find_map(|shape| match &shape.kind {
        ShapeKind::Table(table) => Some([(0, 1), (1, 1)].map(|(r, c)| table.cell(r, c).unwrap().text.text())),
        _ => None,
    });
    assert_eq!(cells.unwrap(), ["Name", "Ships"]);
}

fn with_box(change: impl Fn(&mut Shape)) -> Vec<u8> {
    let new = json!({"rect": [100, 100, 300, 60], "text": "Harbour"});
    changed(
        &[("slide.new", json!({"layout": "Blank"})), ("insert.textBox", new)],
        |deck| {
            let slide = Arc::make_mut(&mut deck.slides[1]);
            change(slide.shapes.last_mut().unwrap());
        },
    )
}

#[test]
fn text_inside_a_stretched_group_is_found_where_it_is_drawn() {
    let bytes = changed(
        &[
            ("slide.new", json!({"layout": "Blank"})),
            (
                "insert.textBox",
                json!({"rect": [100, 100, 200, 60], "text": "Harbour"}),
            ),
            (
                "insert.textBox",
                json!({"rect": [100, 200, 200, 60], "text": "Crane"}),
            ),
            ("edit.selectAll", json!({})),
            ("arrange.group", json!({})),
        ],
        |deck| {
            let slide = Arc::make_mut(&mut deck.slides[1]);
            let group = slide.shapes.last_mut().unwrap();
            assert!(matches!(group.kind, ShapeKind::Group { .. }));
            let place = group.xfrm.as_mut().unwrap();
            (place.x, place.y) = (300.0, 50.0);
            (place.w, place.h) = (place.w * 2.0, place.h * 2.0);
        },
    );
    let mut desk = Desk::with(&bytes, Limits::for_memory(0));
    desk.hold(1, (320.0, 75.0));
    assert_eq!(desk.view.selected_text(), "Harbour");
    let frame = desk.slide().frame.unwrap();
    assert!((frame.x - 300.0).abs() < 1.0 && (frame.width - 400.0).abs() < 1.0);
    let caret = desk.writing().caret;
    assert!(caret.height < 40.0, "letters are not stretched: {caret:?}");
    desk.hold(1, (120.0, 110.0));
    assert_eq!(desk.slide().frame, None);
}

#[test]
fn the_caret_lies_down_in_turned_text() {
    let bytes = with_box(|shape| shape.xfrm.as_mut().unwrap().rot = 90.0);
    let mut desk = Desk::with(&bytes, Limits::for_memory(0));
    desk.hold(1, (250.0, 10.0));
    assert_eq!(desk.view.selected_text(), "Harbour");
    let caret = desk.writing().caret;
    assert!(caret.height < 0.1 && caret.width > 10.0, "{caret:?}");
    let marks = desk.view.marks(0.0, 540.0);
    assert!(marks[0].height > marks[0].width);
}

#[test]
fn hidden_and_locked_shapes_and_slide_numbers_take_no_finger() {
    let untouchable: [fn(&mut Shape); 3] = [
        |shape| shape.hidden = true,
        |shape| shape.locked = true,
        |shape| {
            shape.ph = Some(Placeholder {
                kind: PhType::SlideNum,
                ..Placeholder::default()
            });
        },
    ];
    for change in untouchable {
        let mut desk = Desk::with(&with_box(change), Limits::for_memory(0));
        desk.hold(1, (120.0, 120.0));
        assert_eq!((desk.slide().held, desk.slide().frame), (true, None));
    }
    let table = json!({"rows": 1, "cols": 1, "rect": [100, 100, 400, 100]});
    let commands = [("slide.new", json!({"layout": "Blank"})), ("insert.table", table)];
    let locked = changed(&commands, |deck| {
        let slide = Arc::make_mut(&mut deck.slides[1]);
        slide.shapes.last_mut().unwrap().locked = true;
    });
    let mut desk = Desk::with(&locked, Limits::for_memory(0));
    desk.hold(1, (120.0, 120.0));
    assert_eq!(desk.slide().frame, None);
}

fn two_boxes() -> Vec<u8> {
    let first = json!({"rect": [100, 100, 300, 60], "text": "Harbour"});
    let second = json!({"rect": [150, 100, 300, 60], "text": "Crane"});
    let commands = [
        ("slide.new", json!({"layout": "Blank"})),
        ("insert.textBox", first),
        ("insert.textBox", second),
    ];
    made(&commands)
}

#[test]
fn text_of_a_diagram_takes_no_finger() {
    let commands = [
        ("slide.new", json!({"layout": "Blank"})),
        (
            "insert.smartArt",
            json!({"kind": "process", "items": ["One", "Two", "Three"]}),
        ),
    ];
    let bytes = made(&commands);
    let diagram = &deck_of(&bytes).slides[1].shapes[0];
    assert!(diagram.diagram.is_some());
    let mut desk = Desk::with(&bytes, Limits::for_memory(0));
    for shape in diagram.children() {
        let place = shape.xfrm.unwrap();
        desk.hold(1, (place.x + place.w / 2.0, place.y + place.h / 2.0));
        assert_eq!(desk.slide().frame, None);
    }
}

#[test]
fn the_pencil_stays_in_the_box_whose_word_is_held() {
    let mut desk = Desk::with(&two_boxes(), Limits::for_memory(0));
    desk.hold(1, (115.0, 120.0));
    assert_eq!(desk.view.selected_text(), "Harbour");
    desk.change(SlideStep::Type);
    assert_eq!(desk.paragraph(), ("Harbour", 7));
    desk.step(typed("s"));
    assert_eq!(desk.paragraph().0, "Harbours");
    desk.change(SlideStep::Leave);
    assert_eq!(desk.ask(Change::Slide(SlideStep::Type)), Err(Refusal::default()));
}

#[test]
fn a_format_picked_between_letters_is_worn_by_the_letters_that_follow() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.change(SlideStep::Type);
    desk.format(Format::Bold);
    desk.format(Format::Size(44.0));
    assert_eq!((desk.look().bold, desk.look().size), (true, 44.0));
    assert!(!desk.view.can_undo && !desk.view.unsaved);
    desk.change(SlideStep::Type);
    let compose = |back: usize, text: &str, composed: usize| {
        TextStep::Edit(Edit::Replace {
            back,
            ahead: 0,
            text: text.to_owned(),
            composed,
        })
    };
    desk.step(compose(0, "y", 1));
    desk.step(compose(1, "ya", 2));
    desk.step(compose(2, "yard", 0));
    assert_eq!(desk.paragraph(), ("Builtyard in 1998", 9));
    assert_eq!((desk.look().bold, desk.look().size), (true, 44.0));
    let runs = |deck: &Presentation| -> Vec<(String, Option<bool>)> {
        let text = deck.slides[1].shapes[1].text.as_ref().unwrap();
        let runs = text.paragraphs[0].runs.iter();
        runs.map(|run| (run.text.clone(), run.props.bold)).collect()
    };
    let saved = desk.save();
    let saved = runs(&saved);
    assert_eq!(saved.len(), 3, "{saved:?}");
    assert_eq!((saved[1].0.as_str(), saved[1].1), ("yard", Some(true)));
    assert_ne!(saved[0].1, Some(true));
    desk.undo();
    assert_eq!(desk.paragraph().0, "Built in 1998");
    assert!(!desk.view.can_undo && !desk.look().bold);
}

#[test]
fn a_format_picked_between_letters_is_dropped_when_the_caret_goes_elsewhere() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.change(SlideStep::Type);
    desk.format(Format::Italic);
    desk.format(Format::Italic);
    assert!(!desk.look().italic);
    desk.format(Format::Bold);
    desk.type_at_the_end();
    assert!(!desk.look().bold);
    desk.format(Format::Bold);
    desk.format(Format::Clear);
    desk.step(typed("x"));
    assert!(!desk.look().bold);
}

#[test]
fn every_format_picked_between_letters_shows_in_the_tools() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.change(SlideStep::Type);
    for format in [
        Format::Italic,
        Format::Underline,
        Format::Color("#ff8000".to_owned()),
        Format::Font("Carlito".to_owned()),
        Format::Highlight("#ffff00".to_owned()),
    ] {
        desk.format(format);
    }
    let picked = desk.look().clone();
    assert!(picked.italic && picked.underline && !picked.bold);
    assert_eq!(
        (picked.color.as_str(), picked.font.as_str()),
        ("#ff8000", "Carlito")
    );
    assert_eq!(picked.highlight, "#ffff00");
    desk.step(typed("x"));
    assert_eq!(*desk.look(), picked);
    desk.format(Format::Color(String::new()));
    assert_eq!(desk.look().color, picked.color);
}

#[test]
fn every_part_of_a_slide_is_drawn_where_it_belongs() {
    let desk = Desk::open("notes.pptx");
    for (column, row) in [(0, 0), (1, 0), (0, 1)] {
        let tile = office_core::tiles::Tile { column, row };
        let drawn = desk.view.paint(1, 2.0, tile).rgba;
        let pixels = || drawn.chunks_exact(4);
        assert!(pixels().all(|pixel| pixel[3] == 255), "{column} {row}");
        assert!(
            pixels().filter(|pixel| pixel[0] < 100).count() > 100,
            "{column} {row}"
        );
    }
}

#[test]
fn an_empty_box_whose_file_has_no_text_part_takes_text() {
    let bytes = with_box(|shape| {
        shape.text = None;
        shape.ph = Some(Placeholder {
            kind: PhType::Title,
            ..Placeholder::default()
        });
    });
    assert_eq!(deck_of(&bytes).slides[1].shapes[0].text, None);
    let mut desk = Desk::with(&bytes, Limits::for_memory(0));
    desk.hold(1, (120.0, 120.0));
    assert_eq!(desk.paragraph(), ("", 0));
    desk.step(typed("Winter"));
    assert_eq!(desk.paragraph(), ("Winter", 6));
    assert_eq!(text_of(&desk.save(), 1), "Winter");
}

#[test]
fn backspace_takes_the_letter_before_the_caret() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.change(SlideStep::Type);
    desk.step(TextStep::Edit(Edit::Backspace));
    assert_eq!(desk.paragraph(), ("Buil in 1998", 4));
    desk.undo();
    assert_eq!(desk.paragraph().0, "Built in 1998");
    assert!(!desk.view.can_undo);
}

#[test]
fn a_composed_word_that_is_taken_back_is_one_step() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.change(SlideStep::Type);
    let compose = |back: usize, text: &str, composed: usize| {
        TextStep::Edit(Edit::Replace {
            back,
            ahead: 0,
            text: text.to_owned(),
            composed,
        })
    };
    desk.step(compose(0, "ya", 2));
    desk.step(compose(2, "", 0));
    desk.step(compose(0, "s", 0));
    assert_eq!(desk.paragraph(), ("Builts in 1998", 6));
    desk.undo();
    assert_eq!(desk.paragraph().0, "Built in 1998");
    assert!(!desk.view.can_undo);
}

#[test]
fn backspace_at_the_very_start_changes_nothing() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, TITLE);
    let start = middle(&desk.writing().start);
    desk.tap(1, (start.0 - 1.0, start.1));
    assert_eq!(desk.paragraph(), ("The outer jetty", 0));
    desk.step(TextStep::Edit(Edit::Backspace));
    assert!(!desk.view.can_undo && !desk.view.unsaved);
}

fn dated(text: &str, field: &str, stored: &str) -> Vec<u8> {
    with_box(|shape| {
        let field = RunKind::Field {
            field: field.to_owned(),
        };
        let words = Paragraph {
            runs: vec![
                Run::new(text),
                Run {
                    text: stored.to_owned(),
                    kind: field,
                    ..Run::new("")
                },
                Run::new(" ends"),
            ],
            ..Paragraph::default()
        };
        shape.text.as_mut().unwrap().paragraphs = vec![words];
    })
}

#[test]
fn a_field_is_held_and_cut_as_a_whole() {
    let mut desk = Desk::with(&dated("Of ", "season", "spring 2026"), Limits::for_memory(0));
    let mut held = BTreeSet::new();
    for x in (110..230).step_by(10) {
        desk.hold(1, (f64::from(x), 120.0));
        held.insert(desk.view.selected_text());
    }
    assert!(held.contains("spring 2026"), "{held:?}");
    assert!(!held.contains("spring") && !held.contains("2026"), "{held:?}");
    desk.hold(1, (170.0, 120.0));
    assert_eq!(desk.view.selected_text(), "spring 2026");
    desk.step(TextStep::Cut("spring 2026".to_owned()));
    assert_eq!(desk.paragraph(), ("Of  ends", 3));
}

#[test]
fn the_caret_stands_behind_a_field_as_wide_as_it_is_drawn() {
    let mut desk = Desk::with(&dated("Page ", "slidenum", "1234567"), Limits::for_memory(0));
    desk.hold(1, (110.0, 120.0));
    desk.tap(1, (395.0, 120.0));
    let end = desk.writing().caret.x;
    let mut plain = Desk::with(&dated("Page ", "slidenum", "2"), Limits::for_memory(0));
    plain.hold(1, (110.0, 120.0));
    plain.tap(1, (395.0, 120.0));
    assert!((plain.writing().caret.x - end).abs() < 0.1);
}

#[test]
fn text_that_runs_out_of_its_box_is_found() {
    let bytes = with_box(|shape| {
        shape.xfrm.as_mut().unwrap().h = 10.0;
        let text = shape.text.as_mut().unwrap();
        text.paragraphs.push(Paragraph::new("Crane"));
        text.paragraphs.push(Paragraph::new("Jetty"));
    });
    let mut desk = Desk::with(&bytes, Limits::for_memory(0));
    desk.hold(1, (115.0, 110.0));
    let line = desk.writing().end.height;
    desk.hold(1, (115.0, 108.0 + 2.4 * line));
    assert!(["Crane", "Jetty"].contains(&desk.view.selected_text().as_str()));
}

#[test]
fn backgrounds_that_are_no_color_are_told_apart() {
    let kinds = [
        (
            json!({"gradient": {"stops": [[0, "#ffffff"], [1, "#000000"]]}}),
            "gradient",
        ),
        (json!({"pattern": "pct50"}), "pattern"),
    ];
    for (fill, kind) in kinds {
        let bytes = made(&[("design.background", fill)]);
        let desk = Desk::with(&bytes, Limits::for_memory(0));
        let slide = desk.slide();
        assert_eq!((slide.background_kind, slide.background.as_str()), (kind, ""));
    }
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, NOWHERE);
    assert_eq!(desk.slide().background_kind, "");
}

#[test]
fn backspace_takes_a_field_as_one() {
    let bytes = with_box(|shape| {
        let field = RunKind::Field {
            field: "slidenum".to_owned(),
        };
        let words = Paragraph {
            runs: vec![
                Run::new("Page "),
                Run {
                    text: "12".to_owned(),
                    kind: field,
                    ..Run::new("")
                },
            ],
            ..Paragraph::default()
        };
        shape.text.as_mut().unwrap().paragraphs = vec![words];
    });
    let mut desk = Desk::with(&bytes, Limits::for_memory(0));
    desk.hold(1, (110.0, 120.0));
    desk.tap(1, (395.0, 120.0));
    assert_eq!(desk.paragraph(), ("Page 12", 7));
    desk.step(TextStep::Edit(Edit::Replace {
        back: 1,
        ahead: 0,
        text: String::new(),
        composed: 0,
    }));
    assert_eq!(desk.paragraph(), ("Page ", 5));
}

#[test]
fn a_tap_that_crosses_a_change_lands_where_it_was_meant() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    let end = desk.writing().end;
    let seen = desk.view.spot(1, end.x + 200.0, FIRST_LINE.1).unwrap();
    desk.type_at_the_end();
    desk.step(typed("yard"));
    desk.step(TextStep::Caret(seen.clone()));
    assert_eq!(desk.paragraph(), ("Builtyard in 1998", 17));
    desk.change(SlideStep::Move(3));
    desk.step(TextStep::Caret(seen));
    assert_eq!((desk.slide().page, desk.paragraph().1), (3, 17));
}

#[test]
fn a_slide_that_is_gone_takes_no_finger() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    let seen = desk.view.spot(1, FIRST_LINE.0, FIRST_LINE.1).unwrap();
    desk.change(SlideStep::Delete);
    desk.step(TextStep::Word(seen));
    assert_eq!((desk.slide().held, desk.slide().frame), (false, None));
}

#[test]
fn undo_after_leaving_a_slide_holds_nothing() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.step(typed("Made"));
    desk.change(SlideStep::Leave);
    desk.hold(3, NOWHERE);
    desk.change(SlideStep::Leave);
    desk.undo();
    let slide = desk.slide();
    assert_eq!((slide.page, slide.held, slide.frame), (1, false, None));
    assert!(!desk.view.unsaved);
    assert_eq!(desk.ask(Change::Text(typed("x"))), Err(Refusal::default()));
}

#[test]
fn steps_kept_for_undo_have_a_limit() {
    let limits = Limits {
        heap_bytes: 64 * 1024,
        ..Limits::for_memory(0)
    };
    let mut desk = Desk::with(&sample("notes.pptx"), limits);
    desk.hold(1, FIRST_LINE);
    for _ in 0..12 {
        desk.format(Format::Bold);
    }
    let mut steps = 0;
    while desk.view.can_undo {
        desk.undo();
        steps += 1;
    }
    assert!((1..12).contains(&steps), "{steps} steps");
}

#[test]
fn a_large_table_counts_in_every_step_kept_for_undo() {
    let table = json!({"rows": 2, "cols": 2, "rect": [100, 100, 400, 100]});
    let bytes = changed(&[("insert.table", table)], |deck| {
        let slide = Arc::make_mut(&mut deck.slides[0]);
        for shape in &mut slide.shapes {
            if let ShapeKind::Table(table) = &mut shape.kind {
                table.cell_mut(1, 1).unwrap().text = TextBody::from_text(&"Boats ".repeat(5000));
            }
        }
    });
    let limits = Limits {
        heap_bytes: 16 * 100_000,
        ..Limits::for_memory(0)
    };
    let mut desk = Desk::with(&bytes, limits);
    desk.hold(0, NOWHERE);
    for color in ["#112233", "#223344", "#334455", "#445566", "#556677", "#667788"] {
        desk.change(SlideStep::Background(color.to_owned()));
    }
    let mut steps = 0;
    while desk.view.can_undo {
        desk.undo();
        steps += 1;
    }
    assert!((1..5).contains(&steps), "{steps} steps");
}

#[test]
fn a_saved_deck_keeps_what_was_not_touched() {
    let mut desk = Desk::open("notes.pptx");
    desk.hold(1, FIRST_LINE);
    desk.type_at_the_end();
    desk.step(typed("!"));
    let saved = desk.save();
    assert!(!desk.view.unsaved);
    let before = deck_of(&sample("notes.pptx"));
    assert_eq!(text_of(&saved, 1), text_of(&before, 1).replace("Built", "Built!"));
    for page in [0, 2, 3, 4] {
        assert_eq!(text_of(&saved, page), text_of(&before, page));
        assert_eq!(saved.slides[page].notes, before.slides[page].notes);
        assert_eq!(saved.slides[page].hidden, before.slides[page].hidden);
    }
    desk.undo();
    assert!(desk.view.unsaved);
    desk.redo();
    assert!(!desk.view.unsaved);
}

#[test]
fn moving_slides_that_look_alike_loses_nothing() {
    let mut desk = Desk::open("photos.pptx");
    let pages = desk.view.page_count();
    desk.hold(0, NOWHERE);
    desk.change(SlideStep::Move(pages - 1));
    desk.save_bytes();
    desk.hold(1, NOWHERE);
    desk.change(SlideStep::Move(0));
    assert_eq!(desk.save().slides.len(), pages);
}

#[test]
fn a_deck_that_would_change_its_format_takes_no_changes_but_can_be_copied_from() {
    let mut desk = Desk::named("talk.ppt", &sample("talk.ppt"), Limits::for_memory(0));
    let (page, words) = (0..desk.view.page_count())
        .flat_map(|page| (0..50).map(move |row| (page, (300.0, f64::from(row) * 10.0))))
        .find(|(page, at)| {
            desk.hold(*page, *at);
            desk.writing().selecting
        })
        .unwrap();
    assert!(!desk.view.selected_text().is_empty());
    desk.step(TextStep::Copy(desk.view.selected_text()));
    let other_format = || Err(Refusal("other format".to_owned()));
    let count = desk.view.page_count();
    for step in [
        SlideStep::New,
        SlideStep::Duplicate,
        SlideStep::Hide,
        SlideStep::Delete,
        SlideStep::Move(1),
        SlideStep::Background("ff0000".to_owned()),
    ] {
        assert_eq!(desk.ask(Change::Slide(step.clone())), other_format(), "{step:?}");
    }
    desk.change(SlideStep::Type);
    assert_eq!(desk.ask(Change::Text(typed("x"))), other_format());
    desk.tap(page, words);
    desk.change(SlideStep::Leave);
    assert!(!desk.slide().held);
    assert_eq!((desk.view.page_count(), desk.view.unsaved), (count, false));
}
