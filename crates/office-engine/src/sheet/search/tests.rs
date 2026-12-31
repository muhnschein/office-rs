// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used)]
use crate::search::Search;
use crate::sheet::BookView;
use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::model::{LineInfo, Sheet, StyleId, Visibility, Workbook};
use office_core::search::{Query, MOST_HITS};
use std::sync::Arc;

fn view(fill: impl FnOnce(&mut Workbook)) -> BookView {
    let mut book = Workbook::new();
    fill(&mut book);
    BookView::new(Arc::new(book), 1024)
}

fn write(sheet: &mut Sheet, cells: &[(&str, &str)]) {
    for (at, text) in cells {
        sheet.set_value(CellRef::parse(at).unwrap(), Value::Text((*text).into()));
    }
}

fn found(view: &BookView, word: &str, whole: bool) -> Vec<(usize, String)> {
    let mut search = Search::of(&Query {
        word: word.to_owned(),
        whole,
        match_case: false,
    });
    view.search(&mut search);
    let hits = search.found.hits.into_iter();
    let name = |hit: crate::search::Hit| {
        let area = &hit.areas[0];
        let place = view.place(hit.page, area.x + 1.0, area.y + 1.0).unwrap();
        assert_eq!(&place.areas[0], area);
        (hit.page, place.name)
    };
    hits.map(name).collect()
}

fn names(cells: &[(usize, &str)]) -> Vec<(usize, String)> {
    cells
        .iter()
        .map(|(page, name)| (*page, (*name).to_owned()))
        .collect()
}

#[test]
fn cells_are_found_once_each_row_by_row_and_sheet_by_sheet() {
    let view = view(|book| {
        write(
            book.sheet_mut(0).unwrap(),
            &[
                ("C1", "Larch, larch"),
                ("A3", "larch"),
                ("B2", "oak"),
                ("A2", "The larch"),
            ],
        );
        let mut hidden = Sheet::new("Hidden");
        hidden.visibility = Visibility::Hidden;
        write(&mut hidden, &[("A1", "larch")]);
        let mut last = Sheet::new("Last");
        write(&mut last, &[("B9", "LARCH")]);
        book.sheets.extend([Arc::new(hidden), Arc::new(last)]);
    });
    assert_eq!(
        found(&view, "larch", false),
        names(&[(0, "C1"), (0, "A2"), (0, "A3"), (1, "B9")])
    );
    assert_eq!(found(&view, "larch", true), names(&[(0, "A3"), (1, "B9")]));
    assert_eq!(found(&view, "", false), []);
}

#[test]
fn numbers_are_found_as_they_are_shown() {
    let view = view(|book| {
        let mut percent = book.styles.get(StyleId::default()).clone();
        percent.num_fmt = gridcraft_engine::model::NumFmt::new("0%");
        let style = book.styles.intern(percent);
        let sheet = book.sheet_mut(0).unwrap();
        sheet.set_value(CellRef::new(0, 0), Value::Number(0.25));
        sheet.set_style(CellRef::new(0, 0), style);
        sheet.set_value(CellRef::new(1, 0), Value::Number(25.0));
    });
    assert_eq!(found(&view, "25", false), names(&[(0, "A1"), (0, "A2")]));
    assert_eq!(found(&view, "25%", false), names(&[(0, "A1")]));
    assert_eq!(found(&view, "0.25", false), []);
}

#[test]
fn cells_out_of_sight_are_passed_over_and_merged_ones_are_marked_whole() {
    let view = view(|book| {
        let sheet = book.sheet_mut(0).unwrap();
        write(
            sheet,
            &[
                ("A1", "ice"),
                ("A2", "ice"),
                ("C3", "ice"),
                ("E5", "ice"),
                ("F6", "ice"),
            ],
        );
        let hidden = LineInfo {
            hidden: true,
            ..LineInfo::default()
        };
        sheet.rows.insert(1, hidden);
        sheet.cols.insert(2, hidden);
        sheet.merges.push(RangeRef::parse("E5:F6").unwrap());
        sheet.spill.insert(CellRef::new(0, 1), Value::Text("ice".into()));
    });
    assert_eq!(
        found(&view, "ice", false),
        names(&[(0, "A1"), (0, "B1"), (0, "E5")])
    );
}

#[test]
fn cells_of_merges_that_overlap_are_marked_as_they_are_drawn() {
    let view = view(|book| {
        let sheet = book.sheet_mut(0).unwrap();
        write(sheet, &[("A1", "ice"), ("B2", "ice"), ("C3", "ice")]);
        for range in ["A1:B2", "B2:C3"] {
            sheet.merges.push(RangeRef::parse(range).unwrap());
        }
    });
    let drawn = |at: &str| {
        let at = CellRef::parse(at).unwrap();
        let area = view.page(0).unwrap().0.axes.rect(RangeRef::new(at, at));
        view.place(0, area.x0 + 1.0, area.y0 + 1.0).unwrap().name
    };
    let shown = ["A1", "B2", "C3"].into_iter().filter(|at| drawn(at) == *at);
    let shown: Vec<_> = shown.map(|at| (0, at)).collect();
    assert_eq!(found(&view, "ice", false), names(&shown));
}

#[test]
fn a_sheet_full_of_hits_is_cut_off_and_says_so() {
    let view = view(|book| {
        let sheet = book.sheet_mut(0).unwrap();
        for row in 0..=u32::try_from(MOST_HITS).unwrap() {
            sheet.set_value(CellRef::new(row, 0), Value::Number(1.0));
        }
    });
    let mut search = Search::of(&Query {
        word: "1".to_owned(),
        ..Query::default()
    });
    view.search(&mut search);
    assert_eq!((search.found.hits.len(), search.found.more), (MOST_HITS, true));
}
