// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::region::Locale;
use crate::session::{Change, Session};
use gridcraft_engine::io;
use gridcraft_engine::model::Workbook;
use office_core::Limits;

fn open() -> Session {
    let bytes = io::save_bytes(&Workbook::new(), "a.xlsx").unwrap();
    Session::from_bytes("a.xlsx", &bytes, Limits::for_memory(0), &Locale::default()).unwrap()
}

fn enter(cell: &str, input: &str) -> Change {
    Change::Cell {
        page: 0,
        cell: cell.to_owned(),
        input: input.to_owned(),
    }
}

fn lend(cell: &str, input: &str) -> Change {
    Change::Lend {
        page: 0,
        cell: cell.to_owned(),
        input: input.to_owned(),
    }
}

fn after(open: &mut Session, changes: &[Change]) -> (String, String, bool, bool, bool) {
    for change in changes {
        open.step(1, change).unwrap();
    }
    let view = open.view().unwrap();
    let book = view.book().unwrap().workbook();
    let sheet = book.sheet(0).unwrap();
    let shown = |cell: &str| {
        let at = gridcraft_engine::core::CellRef::parse(cell).unwrap();
        crate::region::offered(book, sheet, at)
    };
    (
        shown("A1"),
        shown("B1"),
        view.unsaved,
        view.can_undo,
        view.can_redo,
    )
}

fn seen(
    one: &str,
    two: &str,
    unsaved: bool,
    can_undo: bool,
    can_redo: bool,
) -> (String, String, bool, bool, bool) {
    (one.to_owned(), two.to_owned(), unsaved, can_undo, can_redo)
}

#[test]
fn taking_back_a_lent_value_leaves_everything_as_before() {
    let mut open = open();
    let lent = after(&mut open, &[lend("B1", "9")]);
    assert_eq!(lent, seen("", "9", true, true, false));
    let taken_back = after(&mut open, &[Change::TakeBack]);
    assert_eq!(taken_back, seen("", "", false, false, false));

    after(&mut open, &[enter("A1", "5"), enter("A1", "6"), Change::Undo]);
    let changes = [
        lend("B1", "1.50"),
        lend("B1", "1.5"),
        lend("B1", "50%"),
        Change::TakeBack,
    ];
    assert_eq!(after(&mut open, &changes), seen("5", "", true, true, true));
    assert_eq!(
        after(&mut open, &[Change::TakeBack]),
        seen("5", "", true, true, true)
    );
    assert_eq!(
        after(&mut open, &[Change::Redo]),
        seen("6", "", true, true, false)
    );
}

#[test]
fn a_lent_value_that_is_entered_is_one_change() {
    for entered in ["12", "1250"] {
        let mut open = open();
        let changes = [
            enter("A1", "5"),
            lend("B1", "50%"),
            lend("B1", "12"),
            enter("B1", entered),
        ];
        assert_eq!(after(&mut open, &changes), seen("5", entered, true, true, false));
        assert_eq!(
            after(&mut open, &[Change::TakeBack]),
            seen("5", entered, true, true, false)
        );
        assert_eq!(after(&mut open, &[Change::Undo]), seen("5", "", true, true, true));
    }
}

#[test]
fn whatever_comes_after_a_lent_value_makes_it_stay() {
    let on_sheets = Change::Sheets {
        page: 0,
        tool: "rename".to_owned(),
        value: "Costs".to_owned(),
    };
    for next in [lend("A1", "3"), enter("A1", "3"), on_sheets] {
        let mut open = open();
        let (.., can_undo, _) = after(&mut open, &[lend("B1", "9"), next.clone()]);
        assert!(can_undo, "{next:?}");
        let (_, kept, ..) = after(&mut open, &[Change::TakeBack]);
        assert_eq!(kept, "9", "{next:?}");
    }
    let mut open = open();
    let changes = [lend("B1", "9"), Change::Undo];
    assert_eq!(after(&mut open, &changes), seen("", "", false, false, true));
}

#[test]
fn a_refused_value_is_not_lent() {
    let mut open = open();
    assert!(open.step(1, &lend("B1", "=1+")).is_err());
    assert_eq!(after(&mut open, &[]), seen("", "", false, false, false));
    after(&mut open, &[enter("A1", "5"), lend("B1", "9")]);
    assert!(open.step(1, &lend("B1", "=1+")).is_err());
    assert_eq!(after(&mut open, &[]), seen("5", "", true, true, false));
    assert_eq!(
        after(&mut open, &[Change::Undo]),
        seen("", "", false, false, true)
    );
}
