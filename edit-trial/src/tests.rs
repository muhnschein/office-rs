use crate::shadow::{Edit, ImeEvent, Shadow};
use crate::word::{Op, Touch, Word};

struct Rig {
    word: Word,
    shadow: Shadow,
}

impl Rig {
    fn new(text: &str, caret: usize) -> Self {
        let mut rig = Rig {
            word: Word::with_text(text),
            shadow: Shadow::default(),
        };
        rig.word.apply(Op::Edit(Edit::Place(caret)));
        rig.shadow.sent = 1;
        rig.settle();
        rig
    }

    fn settle(&mut self) -> bool {
        let v = self.word.view();
        self.shadow.adopt(&v.para, v.seq)
    }

    fn send(&mut self, preedit: &str, commit: &str, from: i32, len: i32) {
        for e in self.shadow.ime(&ImeEvent {
            preedit,
            commit,
            from,
            len,
            place: -1,
        }) {
            self.word.apply(Op::Edit(e));
        }
        assert!(!self.settle(), "the engine and the copy agree");
    }

    fn backspace(&mut self) {
        let e = self.shadow.backspace();
        self.word.apply(Op::Edit(e));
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
    assert_eq!(r.word.text(), "one newtwo");
    assert_eq!(r.shadow.surrounding(), "one two");
    assert_eq!(r.shadow.cursor(), 4);
    r.send("", "new ", 0, 0);
    assert_eq!(r.word.text(), "one new two");
    assert_eq!(r.shadow.cursor(), 8);
}

#[test]
fn a_suggestion_replaces_the_composed_word() {
    let mut r = Rig::new("a  b", 2);
    r.compose("helo");
    r.send("", "hello ", 0, 0);
    assert_eq!(r.word.text(), "a hello  b");
}

#[test]
fn punctuation_takes_back_the_space_after_a_suggestion() {
    let mut r = Rig::new("hello ", 6);
    r.send("", ", ", -1, 1);
    assert_eq!(r.word.text(), "hello, ");
}

#[test]
fn backspacing_into_a_word_composes_it_again() {
    let mut r = Rig::new("say hello now", 9);
    r.backspace();
    r.send("hell", "", -4, 4);
    assert_eq!(r.word.text(), "say hell now");
    assert_eq!(r.shadow.surrounding(), "say  now");
    r.send("hel", "", 0, 0);
    r.send("", "helm ", 0, 0);
    assert_eq!(r.word.text(), "say helm  now");
}

#[test]
fn typing_replaces_a_selection() {
    let mut r = Rig::new("one two three", 0);
    r.word.apply(Op::Touch(Touch::Word { x: 0.0, y: 0.0 }));
    r.settle();
    assert_ne!(r.shadow.cursor(), r.shadow.anchor());
    r.compose("six");
    assert!(r.word.text().starts_with("six"), "{}", r.word.text());
}

#[test]
fn typing_replaces_a_selection_over_two_paragraphs() {
    let mut r = Rig::new("one two\nthree four", 0);
    r.word
        .apply(Op::Run("select.text".into(), serde_json::json!({"text": "two"})));
    let v = r.word.view();
    let e = &v.json["end"];
    r.word.apply(Op::Touch(Touch::Grab { end: true }));
    r.word.apply(Op::Touch(Touch::Drag {
        x: 90.0,
        y: e["y"].as_f64().unwrap_or(0.0) as f32 + 25.0,
    }));
    r.settle();
    let whole = r.word.view().selected;
    assert!(whole.contains('\n') && whole.starts_with("two"), "{whole:?}");
    r.send("x", "", 0, 0);
    assert_eq!(r.word.text().lines().count(), 1, "{:?}", r.word.text());
    assert!(r.word.text().starts_with("one x"));
}

#[test]
fn enter_and_backspace_split_and_join() {
    let mut r = Rig::new("onetwo", 3);
    let e = r.shadow.enter();
    r.word.apply(Op::Edit(e));
    assert!(!r.settle());
    assert_eq!(r.word.text(), "one\ntwo");
    assert_eq!(r.shadow.surrounding(), "two");
    r.backspace();
    r.settle();
    assert_eq!(r.word.text(), "onetwo");
    assert_eq!((r.shadow.surrounding(), r.shadow.cursor()), ("onetwo".into(), 3));
}

#[test]
fn emoji_and_accents_count_as_the_keyboard_counts() {
    let mut r = Rig::new("a👍🏽e\u{301} b", 6);
    assert_eq!(r.shadow.cursor(), 8);
    r.backspace();
    r.settle();
    assert_eq!(r.word.text(), "a👍🏽e\u{301}b");
    r.backspace();
    assert!(!r.settle());
    r.backspace();
    r.settle();
    assert_eq!(r.word.text(), "ab", "{:?}", r.shadow.surrounding());
}

#[test]
fn edits_sent_before_an_answer_arrive_in_order() {
    let mut r = Rig::new("", 0);
    let mut late = Vec::new();
    for (p, c) in [
        ("h", ""),
        ("hi", ""),
        ("", "hi "),
        ("y", ""),
        ("yo", ""),
        ("", "yo."),
    ] {
        late.extend(r.shadow.ime(&ImeEvent {
            preedit: p,
            commit: c,
            from: 0,
            len: 0,
            place: -1,
        }));
    }
    let v = r.word.view();
    assert!(!r.shadow.adopt(&v.para, v.seq));
    assert_eq!(r.shadow.surrounding(), "hi yo.");
    for e in late {
        r.word.apply(Op::Edit(e));
    }
    assert!(!r.settle());
    assert_eq!(r.word.text(), "hi yo.");
}

#[test]
fn typing_is_one_undo_step_and_each_backspace_another() {
    let mut r = Rig::new("", 0);
    let before = r.word.undo_depth();
    for w in ["the", "new", "deck", "holds"] {
        r.compose(w);
        r.send("", &format!("{w} "), 0, 0);
    }
    r.backspace();
    r.backspace();
    r.send("hold", "", -4, 4);
    r.send("", "hold ", 0, 0);
    assert_eq!(r.word.text(), "the new deck hold ");
    let mut seen = vec![];
    while r.word.undo_depth() > before {
        r.word.apply(Op::Run("edit.undo".into(), serde_json::json!({})));
        seen.push(r.word.text());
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
        assert_eq!(v["tried"]["value"], json!(8.0), "{}", v["tried"]);
        assert_eq!(v["input"], "");
        s.apply(Op::Set("=A1+C1".into()));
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
    fn a_changed_cell_recalculates_what_depends_on_it() {
        let (_dir, mut s) = budget();
        s.apply(Op::Run("selection.set".into(), json!({"cell": "A1"})));
        s.apply(Op::Set("10".into()));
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
    fn places_count_in_the_units_the_text_field_uses() {
        assert_eq!(point("=\"🛶\"&", 6, None, "B5"), pointed("=\"🛶\"&B5", 8, 6));
    }
}

#[test]
fn a_tile_from_the_near_part_of_the_page_looks_the_same() {
    use kurbo::Affine;
    use wordcraft_render::{RenderOptions, render_region};
    let sample = concat!(env!("CARGO_MANIFEST_DIR"), "/samples/jetty.docx");
    let mut w = Word::open(sample, 250.0, true).expect("run make-samples.py first");
    let v = w.view();
    let page = &v.layout.pages[0];
    for row in 0..(f64::from(page.h) * 4.32 / 512.0) as i32 {
        let y = f64::from(row) * 512.0;
        let view = Affine::translate((0.0, -y)) * Affine::scale(4.32);
        let whole = render_region(&v.doc, page, 1080, 512, view, &RenderOptions::default()).pixels;
        assert!(v.tile(0.0, y, 1080, 512, 4.32) == whole, "row {row}");
    }
}
