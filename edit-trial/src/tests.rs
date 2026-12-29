use crate::desk::{Desk, Input};
use crate::shadow::Edit;
use crate::word::{Op, Touch, Word};
use serde_json::json;
use std::collections::VecDeque;

struct Rig {
    word: Word,
    desk: Desk,
    late: VecDeque<Op>,
}

impl Rig {
    fn new(text: &str, caret: usize) -> Self {
        let mut word = Word::with_text(text);
        word.apply(Op::Edit(Edit::Place(caret)));
        let mut desk = Desk::default();
        desk.sent = 1;
        let mut rig = Rig {
            word,
            desk,
            late: VecDeque::new(),
        };
        rig.settle();
        rig
    }

    fn give(&mut self, input: Input) {
        let late = &mut self.late;
        self.desk.give(input, &mut |op| late.push_back(op));
    }

    fn ime(&mut self, preedit: &str, commit: &str, from: i32, len: i32) {
        self.give(Input::Ime {
            preedit: preedit.into(),
            commit: commit.into(),
            from,
            len,
            place: -1,
        });
    }

    fn work(&mut self) {
        for op in std::mem::take(&mut self.late) {
            self.word.apply(op);
        }
        let v = self.word.view();
        let late = &mut self.late;
        self.desk.adopt(&v, &mut |op| late.push_back(op));
    }

    fn settle(&mut self) {
        self.work();
        while !self.late.is_empty() {
            self.work();
        }
        assert_eq!(self.word.view().para, self.desk.shadow.para());
    }

    fn agreed(&mut self) {
        for op in std::mem::take(&mut self.late) {
            self.word.apply(op);
        }
        assert_eq!(self.word.view().para, self.desk.shadow.para());
        self.settle();
        assert!(!self.desk.reset, "the keyboard keeps its word");
    }

    fn send(&mut self, preedit: &str, commit: &str, from: i32, len: i32) {
        self.ime(preedit, commit, from, len);
        self.agreed();
    }

    fn key(&mut self, input: Input) {
        self.give(input);
        self.agreed();
    }

    fn select(&mut self, text: &str) {
        self.give(Input::Run("select.text".into(), json!({"text": text})));
        self.settle();
    }

    fn at(&mut self, what: &str) -> (f32, f32) {
        let v = self.word.view().json[what].clone();
        let g = |k: &str| v[k].as_f64().unwrap_or(0.0) as f32;
        (g("x"), g("y") + g("h") / 2.0)
    }

    fn place_of(&mut self, text: &str) -> (f32, f32) {
        self.select(text);
        self.at("end")
    }

    fn doc(&self) -> String {
        self.word.text()
    }

    fn compose(&mut self, word: &str) {
        for n in 1..=word.chars().count() {
            self.send(&word.chars().take(n).collect::<String>(), "", 0, 0);
        }
    }
}

#[test]
fn a_composed_word_is_in_the_page_while_it_is_typed() {
    let mut r = Rig::new("one two", 4);
    r.compose("new");
    assert_eq!(r.doc(), "one newtwo");
    assert_eq!(r.desk.shadow.surrounding(), "one two");
    assert_eq!(r.desk.shadow.cursor(), 4);
    r.send("", "new ", 0, 0);
    assert_eq!(r.doc(), "one new two");
    assert_eq!(r.desk.shadow.cursor(), 8);
}

#[test]
fn a_suggestion_replaces_the_composed_word() {
    let mut r = Rig::new("a  b", 2);
    r.compose("helo");
    r.send("", "hello ", 0, 0);
    assert_eq!(r.doc(), "a hello  b");
}

#[test]
fn punctuation_takes_back_the_space_after_a_suggestion() {
    let mut r = Rig::new("hello ", 6);
    r.send("", ", ", -1, 1);
    assert_eq!(r.doc(), "hello, ");
}

#[test]
fn backspacing_into_a_word_composes_it_again() {
    let mut r = Rig::new("say hello now", 9);
    r.key(Input::Backspace);
    r.send("hell", "", -4, 4);
    assert_eq!(r.doc(), "say hell now");
    assert_eq!(r.desk.shadow.surrounding(), "say  now");
    r.send("hel", "", 0, 0);
    r.send("", "helm ", 0, 0);
    assert_eq!(r.doc(), "say helm  now");
}

#[test]
fn a_replacement_that_does_not_fit_the_text_is_refused_and_the_keyboard_told() {
    let mut r = Rig::new("one two", 7);
    r.ime("hell", "", -4, 4);
    r.settle();
    assert_eq!(r.doc(), "one two");
    assert!(r.desk.reset);
}

#[test]
fn typing_replaces_a_selection() {
    let mut r = Rig::new("one two three", 0);
    r.select("two");
    assert_eq!((r.desk.shadow.anchor(), r.desk.shadow.cursor()), (4, 7));
    r.compose("six");
    assert_eq!(r.doc(), "one six three");
}

#[test]
fn typing_over_a_selection_into_the_next_paragraph_keeps_the_word_going() {
    let mut r = Rig::new("one two\nthree four", 0);
    let (x, y) = r.place_of("three");
    r.select("two");
    r.give(Input::Touch(Touch::Grab { end: true }));
    r.give(Input::Touch(Touch::Drag { x, y }));
    r.settle();
    assert_eq!(r.word.view().selected, "two\nthree");
    r.ime("x", "", 0, 0);
    r.settle();
    r.ime("xy", "", 0, 0);
    r.settle();
    assert_eq!(r.doc(), "one xy four");
    assert!(!r.desk.reset);
    assert!(r.desk.shadow.composing());
}

#[test]
fn enter_and_backspace_split_and_join() {
    let mut r = Rig::new("onetwo", 3);
    r.key(Input::Enter);
    assert_eq!(r.doc(), "one\ntwo");
    assert_eq!(r.desk.shadow.surrounding(), "two");
    r.give(Input::Backspace);
    r.ime("x", "", 0, 0);
    r.settle();
    assert_eq!(r.doc(), "onextwo");
    assert!(!r.desk.reset);
}

#[test]
fn backspace_takes_what_the_keyboard_counts() {
    let mut r = Rig::new("a cafe\u{301}", 7);
    r.key(Input::Backspace);
    assert_eq!(r.doc(), "a cafe");
    r.send("cafe", "", -4, 4);
    assert_eq!(r.doc(), "a cafe");
    let mut r = Rig::new("a👍b", 2);
    assert_eq!(r.desk.shadow.cursor(), 3);
    r.key(Input::Backspace);
    assert_eq!(r.doc(), "ab");
}

#[test]
fn keys_sent_before_an_answer_arrive_in_order() {
    let mut r = Rig::new("", 0);
    for (p, c) in [("h", ""), ("hi", ""), ("", "hi "), ("y", ""), ("", "yo.")] {
        r.ime(p, c, 0, 0);
    }
    assert_eq!(r.desk.shadow.surrounding(), "hi yo.");
    r.agreed();
    assert_eq!(r.doc(), "hi yo.");
}

#[test]
fn keys_after_a_tap_wait_until_the_caret_is_there() {
    let mut r = Rig::new("hello \nabcdef", 6);
    let (x, y) = r.place_of("abcdef");
    let (left, top) = r.place_of("hello");
    r.give(Input::Touch(Touch::Caret { x: left, y: top }));
    r.settle();
    r.give(Input::Touch(Touch::Caret { x, y }));
    r.ime("", ", ", -1, 1);
    r.settle();
    assert_eq!(r.doc(), "hello \nabcdef, ");
}

#[test]
fn a_word_taken_back_after_a_tap_does_not_land_in_the_new_place() {
    let mut r = Rig::new("say hello\none two", 9);
    let (x, y) = r.place_of("one two");
    r.give(Input::Touch(Touch::Caret { x, y }));
    r.give(Input::Backspace);
    r.ime("hell", "", -4, 4);
    r.settle();
    assert_eq!(r.doc(), "say hello\none tw");
    assert!(r.desk.reset);
}

#[test]
fn keys_after_undo_wait_for_it() {
    let mut r = Rig::new("alpha beta", 10);
    r.send("", " gamma ", 0, 0);
    r.give(Input::Run("edit.undo".into(), json!({})));
    r.ime("", ", ", -1, 1);
    r.settle();
    assert_eq!(r.doc(), "alpha beta, ");
}

#[test]
fn a_hardware_key_keeps_the_composed_word() {
    let mut r = Rig::new("", 0);
    r.compose("hel");
    r.key(Input::Typed("x".into()));
    assert_eq!(r.doc(), "helx");
}

#[test]
fn cut_can_take_all_of_a_long_selection() {
    let long = "word ".repeat(2000);
    let mut r = Rig::new(&long, 0);
    r.give(Input::Run("select.all".into(), json!({})));
    r.settle();
    assert_eq!(r.word.view().selected.trim_end(), long.trim_end());
}

#[test]
fn a_held_word_stays_marked_in_both_directions() {
    let mut r = Rig::new("one two three", 0);
    let two = r.place_of("two");
    let (one, three) = (r.place_of("one"), r.place_of("three"));
    let start = |p: (f32, f32)| Touch::Stretch {
        x: p.0 - 100.0,
        y: p.1,
    };
    r.give(Input::Touch(Touch::Word {
        x: two.0 - 3.0,
        y: two.1,
    }));
    r.give(Input::Touch(start(one)));
    r.settle();
    assert_eq!(r.word.view().selected, "one two");
    r.give(Input::Touch(Touch::Stretch {
        x: three.0,
        y: three.1,
    }));
    r.settle();
    assert_eq!(r.word.view().selected, "two three");
}

#[test]
fn a_dragged_handle_stays_with_the_finger_when_it_passes_the_other() {
    let mut r = Rig::new("one two three", 0);
    let (x, y) = r.place_of("one");
    r.select("two");
    r.give(Input::Touch(Touch::Grab { end: true }));
    r.give(Input::Touch(Touch::Drag { x, y }));
    r.settle();
    assert_eq!(r.word.view().selected, " ");
    assert_eq!(r.at("caret").0, x);
}

#[test]
fn a_tap_elsewhere_starts_a_new_undo_step() {
    let mut r = Rig::new("one two", 4);
    let (ax, ay) = r.place_of("one");
    let (bx, by) = r.place_of("two");
    let start = r.doc();
    r.give(Input::Touch(Touch::Caret { x: ax, y: ay }));
    r.settle();
    r.send("", "a", 0, 0);
    let once = r.doc();
    r.give(Input::Touch(Touch::Caret { x: bx, y: by }));
    r.settle();
    r.send("", "b", 0, 0);
    r.word.apply(Op::Run("edit.undo".into(), json!({})));
    assert_eq!(r.doc(), once);
    r.word.apply(Op::Run("edit.undo".into(), json!({})));
    assert_eq!(r.doc(), start);
}

#[test]
fn typing_is_one_undo_step_and_each_backspace_another() {
    let mut r = Rig::new("", 0);
    let before = r.word.undo_depth();
    for w in ["the", "new", "deck", "holds"] {
        r.compose(w);
        r.send("", &format!("{w} "), 0, 0);
    }
    r.key(Input::Backspace);
    r.key(Input::Backspace);
    r.send("hold", "", -4, 4);
    r.send("", "hold ", 0, 0);
    assert_eq!(r.doc(), "the new deck hold ");
    let mut seen = vec![];
    while r.word.undo_depth() > before {
        r.word.apply(Op::Run("edit.undo".into(), json!({})));
        seen.push(r.doc());
    }
    assert_eq!(
        seen,
        [
            "the new deck hold",
            "the new deck holds",
            "the new deck holds ",
            ""
        ]
    );
}

fn same_as_whole(w: &mut Word, name: &str) {
    use kurbo::Affine;
    use wordcraft_render::{RenderOptions, render_region};
    let v = w.view();
    let page = &v.layout.pages[0];
    for row in 0..=(f64::from(page.h) * 4.32 / 512.0) as i32 {
        let y = f64::from(row) * 512.0;
        let view = Affine::translate((0.0, -y)) * Affine::scale(4.32);
        let whole = render_region(&v.doc, page, 1080, 512, view, &RenderOptions::default()).pixels;
        assert!(v.tile(0.0, y, 1080, 512, 4.32) == whole, "{name} row {row}");
    }
}

#[test]
fn a_tile_from_the_near_part_of_the_page_looks_the_same() {
    let sample = concat!(env!("CARGO_MANIFEST_DIR"), "/samples/jetty.docx");
    let mut w = Word::open(sample, 250.0, true).expect("run make-samples.py first");
    same_as_whole(&mut w, "jetty");
    let filler = "words that wrap over the page\n".repeat(12);
    for commands in [
        vec![("insert.dropCap", json!({"lines": 10}))],
        vec![
            ("format.size", json!({"size": 200.0})),
            ("para.lineSpacing", json!({"exactly": 12.0})),
        ],
    ] {
        let mut w = Word::with_text(&format!("{filler}Big\n{filler}"));
        w.apply(Op::Run("select.text".into(), json!({"text": "Big"})));
        for (id, v) in commands {
            w.apply(Op::Run(id.into(), v));
            assert_eq!(w.view().json["note"], "", "{id}");
        }
        same_as_whole(&mut w, "tall");
    }
}

mod sheets {
    use crate::formula::{Pointed, point};
    use crate::sheet::{Op, Sheet};
    use gridcraft_engine::Session;
    use serde_json::json;

    fn budget() -> (tempfile::TempDir, Sheet) {
        let dir = tempfile::tempdir().expect("a folder");
        let path = dir.path().join("budget.xlsx");
        let mut s = Session::new();
        s.execute("file.new", json!({})).expect("a new book");
        for (cell, input) in [("A1", "2"), ("B1", "3"), ("C1", "=A1*B1")] {
            s.execute("selection.set", json!({"cell": cell}))
                .expect("selects");
            s.execute("cell.set", json!({"input": input})).expect("sets");
        }
        let wb = &s.documents()[s.active_index()].wb;
        std::fs::write(
            &path,
            gridcraft_engine::io::save_bytes(wb, path.to_str().unwrap()).expect("saves"),
        )
        .expect("writes");
        let sheet = Sheet::open(path.to_str().unwrap()).expect("opens");
        (dir, sheet)
    }

    fn set(cell: &str, input: &str) -> Op {
        Op::Set {
            cell: cell.into(),
            input: input.into(),
        }
    }

    fn centre(s: &mut Sheet, col: usize, row: usize) -> (f32, f32) {
        let r = s.view().json["rect"].clone();
        let g = |k: &str| r[k].as_f64().unwrap_or(0.0) as f32;
        (g("w") * (col as f32 + 0.5), g("h") * (row as f32 + 0.5))
    }

    #[test]
    fn a_tapped_cell_shows_its_formula_and_result() {
        let (_dir, mut s) = budget();
        s.apply(Op::Run("selection.set".into(), json!({"cell": "A1"})));
        let (x, y) = centre(&mut s, 2, 0);
        s.apply(Op::Tap { x, y, select: true });
        let v = s.view().json;
        assert_eq!(
            (v["cell"].as_str(), v["input"].as_str(), v["shown"].as_str()),
            (Some("C1"), Some("=A1*B1"), Some("6"))
        );
    }

    #[test]
    fn a_formula_can_be_tried_without_changing_the_sheet() {
        let (_dir, mut s) = budget();
        s.apply(Op::Run("selection.set".into(), json!({"cell": "D1"})));
        s.apply(Op::Try("=A1+C1".into()));
        let v = s.view().json;
        assert_eq!(v["tried"]["value"], json!("8"), "{}", v["tried"]);
        assert_eq!(v["input"], "");
        s.apply(set("D1", "=A1+C1"));
        let v = s.view().json;
        assert_eq!(
            (v["input"].as_str(), v["shown"].as_str()),
            (Some("=A1+C1"), Some("8"))
        );
    }

    #[test]
    fn an_unfinished_formula_reports_an_error_and_no_value() {
        let (_dir, mut s) = budget();
        s.apply(Op::Try("=A1+".into()));
        let v = s.view().json;
        assert!(v["tried"]["error"].is_string(), "{}", v["tried"]);
    }

    #[test]
    fn a_refused_formula_is_reported_and_the_cell_stays() {
        let (_dir, mut s) = budget();
        s.apply(set("C1", "=SUM("));
        let v = s.view().json;
        assert_eq!(v["set"]["cell"], "C1");
        assert!(v["set"]["error"].is_string(), "{}", v["set"]);
        s.apply(Op::Run("selection.set".into(), json!({"cell": "C1"})));
        assert_eq!(s.view().json["input"], "=A1*B1");
    }

    #[test]
    fn a_formula_that_gives_an_error_says_which() {
        let (_dir, mut s) = budget();
        s.apply(Op::Try("=1/0".into()));
        assert_eq!(s.view().json["tried"]["error"], "#DIV/0!");
    }

    #[test]
    fn an_answer_is_not_lost_when_the_next_view_comes_first() {
        let (_dir, mut s) = budget();
        s.apply(Op::Try("=A1".into()));
        let earlier = s.view();
        let mut newer = s.view();
        assert!(newer.json["tried"].is_null());
        newer.keep_news_of(&earlier);
        assert_eq!(newer.json["tried"]["value"], "2");
    }

    #[test]
    fn a_changed_cell_recalculates_what_depends_on_it() {
        let (_dir, mut s) = budget();
        s.apply(set("A1", "10"));
        s.apply(Op::Run("selection.set".into(), json!({"cell": "C1"})));
        assert_eq!(s.view().json["shown"], "30");
    }

    #[test]
    fn a_tap_for_a_reference_leaves_the_edited_cell_selected() {
        let (_dir, mut s) = budget();
        s.apply(Op::Run("selection.set".into(), json!({"cell": "D1"})));
        let (x, y) = centre(&mut s, 1, 0);
        s.apply(Op::Tap { x, y, select: false });
        let v = s.view().json;
        assert_eq!(
            (v["cell"].as_str(), v["tapped"]["name"].as_str()),
            (Some("D1"), Some("B1"))
        );
    }

    fn pointed(text: &str, caret: usize, start: usize) -> Option<Pointed> {
        Some(Pointed {
            text: text.into(),
            caret,
            start,
        })
    }

    #[test]
    fn a_tapped_cell_goes_in_where_a_value_belongs() {
        assert_eq!(point("=", 1, None, "B5"), pointed("=B5", 3, 1));
        assert_eq!(point("=SUM(,1)", 5, None, "B5"), pointed("=SUM(B5,1)", 7, 5));
        assert_eq!(point("=A1", 3, None, "B5"), None);
        assert_eq!(point("12", 2, None, "B5"), None);
        assert_eq!(point("=\"a+", 4, None, "B5"), None);
    }

    #[test]
    fn a_second_tap_replaces_the_reference_just_put_in() {
        assert_eq!(point("=A1+B5", 6, Some(4), "C6"), pointed("=A1+C6", 6, 4));
    }

    #[test]
    fn a_tap_after_an_operator_adds_and_keeps_what_was_typed() {
        assert_eq!(point("=B2+", 4, Some(1), "C3"), pointed("=B2+C3", 6, 4));
        assert_eq!(point("=B2*7+1", 7, Some(1), "C3"), None);
    }

    #[test]
    fn a_reference_is_replaced_whole_wherever_the_caret_stands_in_it() {
        assert_eq!(point("=A12", 3, Some(1), "B5"), pointed("=B5", 3, 1));
        assert_eq!(point("=A12+C3", 1, None, "B5"), pointed("=B5+C3", 3, 1));
        assert_eq!(point("=2", 1, None, "B5"), None);
        assert_eq!(point("=B10+1", 2, None, "C9"), pointed("=C9+1", 3, 1));
        assert_eq!(point("=$B$10", 3, None, "C9"), pointed("=C9", 3, 1));
        assert_eq!(point("=LOG10(2)", 3, None, "C9"), None);
        assert_eq!(point("=\"B10\"", 3, None, "C9"), None);
    }

    #[test]
    fn a_result_names_the_input_it_belongs_to() {
        let (_dir, mut s) = budget();
        s.apply(Op::Try("=6*7".into()));
        let v = s.view().json;
        assert_eq!(
            (v["tried"]["input"].as_str(), v["tried"]["value"].as_str()),
            (Some("=6*7"), Some("42"))
        );
    }

    #[test]
    fn places_count_in_the_units_the_text_field_uses() {
        assert_eq!(point("=\"🛶\"&", 6, None, "B5"), pointed("=\"🛶\"&B5", 8, 6));
    }
}
