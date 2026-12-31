// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit::{set_cell, use_tool};
use super::edit_tests::{book, text, typed};
use super::sketch::{Drawn, Sketch};
use super::BookView;
use crate::session::Change;
use gridcraft_engine::model::CalcMode;
use gridcraft_engine::{io, Session};
use serde_json::json;
use std::sync::Arc;

fn cell(cell: &str, input: &str) -> Change {
    Change::Cell {
        page: 0,
        cell: cell.to_owned(),
        input: input.to_owned(),
    }
}

fn area(area: &str, tool: &str) -> Change {
    Change::Area {
        page: 0,
        area: area.to_owned(),
        tool: tool.to_owned(),
        value: String::new(),
    }
}

fn view(session: &Session) -> BookView {
    BookView::new(Arc::clone(book(session)), 1024)
}

fn real() -> Session {
    typed(&[("A1", "1"), ("B1", "=A1*10")])
}

fn sketch(real: &Session) -> Sketch {
    let mut sketch = Sketch::new(1024);
    assert!(sketch.settle(0, Some(&view(real))).is_none());
    sketch
}

fn shown(drawn: &Drawn, cells: &str) -> Vec<String> {
    let of = |cell| text(&drawn.book.book, 0, cell);
    cells.split(' ').map(of).collect()
}

#[test]
fn a_typed_value_shows_before_the_results_that_need_it() {
    let mut sketch = sketch(&real());
    let first = sketch.step(1, cell("A1", "5")).unwrap();
    assert_eq!(
        (first.last, shown(&first, "A1 B1")),
        (1, vec!["5".into(), "10".into()])
    );
    let second = sketch.step(2, cell("C1", "=A1+1")).unwrap();
    assert_eq!(shown(&second, "A1 B1 C1"), ["5", "10", "6"]);
}

#[test]
fn a_number_typed_over_a_spilled_one_is_added_once() {
    let mut sketch = sketch(&typed(&[("A1", "=SEQUENCE(4)")]));
    let drawn = sketch.step(1, cell("A2", "100")).unwrap();
    assert_eq!(drawn.book.sum(0, "A1:A4").as_deref(), Some("108"));
}

#[test]
fn nothing_is_drawn_before_there_is_a_book() {
    let mut sketch = Sketch::new(1024);
    assert!(sketch.step(1, cell("A1", "5")).is_none());
    let drawn = sketch.settle(0, Some(&view(&real()))).unwrap();
    assert_eq!((drawn.last, shown(&drawn, "A1")), (1, vec!["5".into()]));
}

#[test]
fn only_steps_the_real_book_lacks_are_applied_again() {
    let mut real = real();
    let mut sketch = sketch(&real);
    for (number, value) in [(1, "5"), (2, "6")] {
        sketch.step(number, cell("A1", value)).unwrap();
    }
    sketch.step(3, cell("C1", "7")).unwrap();
    set_cell(&mut real, 0, "A1", "50").unwrap();
    let drawn = sketch.settle(2, Some(&view(&real))).unwrap();
    assert_eq!(drawn.last, 3);
    assert_eq!(shown(&drawn, "A1 B1 C1"), ["50", "500", "7"]);
    assert!(sketch.settle(3, Some(&view(&real))).is_none());
    assert_eq!(text(sketch.scratch().book().unwrap(), 0, "C1"), "");
}

#[test]
fn a_refused_step_changes_nothing() {
    let mut sketch = sketch(&real());
    sketch.step(1, cell("A1", "5")).unwrap();
    let before = Arc::clone(sketch.scratch().book().unwrap());
    assert!(sketch.step(2, cell("A1", "=1+")).is_none());
    assert!(sketch.step(3, area("nowhere", "clear")).is_none());
    assert!(Arc::ptr_eq(sketch.scratch().book().unwrap(), &before));
    let next = sketch.step(4, cell("C1", "7")).unwrap();
    assert_eq!(
        (next.last, shown(&next, "A1 C1")),
        (4, vec!["5".into(), "7".into()])
    );
}

#[test]
fn a_step_that_moves_cells_stops_the_drawing_until_the_real_one_has_it() {
    for moving in [
        "insertRows",
        "insertRowsBelow",
        "deleteRows",
        "insertColumns",
        "deleteColumns",
        "sortUp",
        "paste",
    ] {
        let mut real = real();
        let mut sketch = sketch(&real);
        assert!(sketch.step(1, area("A1", moving)).is_none(), "{moving}");
        assert!(sketch.step(2, cell("C1", "7")).is_none(), "{moving}");
        assert!(sketch.settle(0, Some(&view(&real))).is_none(), "{moving}");
        assert!(sketch.step(3, cell("C2", "8")).is_none(), "{moving}");
        use_tool(&mut real, 0, "A1", "insertRows", "").unwrap();
        let drawn = sketch.settle(1, Some(&view(&real))).unwrap();
        assert_eq!(
            (drawn.last, shown(&drawn, "A2 C1 C2")),
            (3, vec!["1".into(), "7".into(), "8".into()])
        );
        assert!(sketch.step(4, cell("C3", "9")).is_some(), "{moving}");
    }
}

#[test]
fn steps_before_a_move_are_still_shown() {
    let real = real();
    let mut sketch = sketch(&real);
    sketch.step(1, cell("A1", "5"));
    sketch.step(2, area("A1", "insertRows"));
    sketch.step(3, cell("A1", "6"));
    let drawn = sketch.settle(0, Some(&view(&real))).unwrap();
    assert_eq!((drawn.last, shown(&drawn, "A1")), (1, vec!["5".into()]));
}

#[test]
fn copying_and_cutting_keep_the_drawing_going() {
    let mut sketch = sketch(&real());
    assert!(sketch.step(1, area("A1", "copy")).is_none());
    assert!(sketch.step(2, area("A1", "cut")).is_none());
    let drawn = sketch.step(3, area("A1:A3", "fillDown")).unwrap();
    assert_eq!(shown(&drawn, "A1 A2 A3 B1"), ["1", "1", "1", "10"]);
}

#[test]
fn a_column_is_drawn_at_its_new_width_at_once() {
    let mut sketch = sketch(&real());
    let width = |drawn: &Drawn| drawn.book.block(0, "B1", "B1").unwrap().area.width;
    let before = width(&sketch.step(1, cell("A1", "5")).unwrap());
    let wider = Change::Area {
        page: 0,
        area: "B1".to_owned(),
        tool: "columnWidth".to_owned(),
        value: "20".to_owned(),
    };
    let drawn = sketch.step(2, wider).unwrap();
    assert!(width(&drawn) > before * 2.0);
    assert!(sketch.step(3, cell("C1", "7")).is_some());
}

#[test]
fn a_copy_nobody_shows_is_let_go() {
    let real = real();
    let mut sketch = sketch(&real);
    let held = |sketch: &mut Sketch| Arc::downgrade(sketch.scratch().book().unwrap());
    drop(sketch.step(1, cell("A1", "5")));
    let typed_over = held(&mut sketch);
    drop(sketch.step(2, cell("A1", "6")));
    assert!(typed_over.upgrade().is_none());
    sketch.step(3, area("A1", "copy"));
    let copied = held(&mut sketch);
    sketch.settle(3, Some(&view(&real)));
    assert!(copied.upgrade().is_none());
}

#[test]
fn the_real_book_keeps_its_calculation_and_its_undo() {
    let mut real = real();
    let mut sketch = sketch(&real);
    let undo = real.doc().unwrap().undo.len();
    sketch.step(1, cell("A1", "5")).unwrap();
    sketch.settle(0, Some(&view(&real))).unwrap();
    assert_eq!(real.doc().unwrap().undo.len(), undo);
    set_cell(&mut real, 0, "A1", "5").unwrap();
    assert!(sketch.settle(1, Some(&view(&real))).is_none());
    let bytes = io::save_bytes(book(&real), "a.xlsx").unwrap();
    let (saved, _) = io::open_bytes("a.xlsx", &bytes).unwrap();
    assert_eq!(saved.calc.mode, CalcMode::Automatic);
    assert_eq!(text(&saved, 0, "B1"), "50");
    assert_eq!(sketch.scratch().book().unwrap().calc.mode, CalcMode::Manual);
    real.execute("edit.undo", json!({})).unwrap();
    assert_eq!(
        (text(book(&real), 0, "A1"), text(book(&real), 0, "B1")),
        ("1".into(), "10".into())
    );
    assert_eq!(real.doc().unwrap().undo.len(), undo);
}

#[test]
fn pictures_decoded_for_the_document_serve_its_sketch() {
    let real = real();
    let shown = view(&real);
    let mut sketch = Sketch::new(1024);
    assert!(sketch.settle(0, Some(&shown)).is_none());
    let drawn = sketch.step(1, cell("A1", "2")).unwrap();
    assert!(Arc::ptr_eq(&drawn.book.decoded(), &shown.decoded()));
}
