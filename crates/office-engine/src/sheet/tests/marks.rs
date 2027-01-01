// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::arithmetic_side_effects)]
use super::*;
use gridcraft_engine::model::{AutoFilter, Comment, FilterCriterion, NumFmt};

fn plain(book: &mut Workbook) -> &mut Sheet {
    let sheet = sheet(book);
    sheet.show_gridlines = false;
    sheet.default_col_width = 60.0;
    sheet.default_row_height = 20.0;
    sheet
}

fn inked(raster: &Raster, column: u32, row: u32) -> usize {
    let cell = (0..60).flat_map(|x| (0..20).map(move |y| (column * 60 + x, row * 20 + y)));
    cell.filter(|(x, y)| raster.pixel(*x, *y).unwrap() != [255; 4])
        .count()
}

fn first_tile(book: &BookView) -> Raster {
    book.paint(0, 1.0, &Tile { column: 0, row: 0 }.area())
}

#[test]
fn header_cells_of_a_filter_carry_a_button() {
    let raster = first_tile(&view(|book| {
        plain(book).autofilter = Some(AutoFilter {
            range: range("B2:D9"),
            criteria: vec![(2, FilterCriterion::AboveAverage(true))],
        });
    }));
    let row = |row: u32| [0, 1, 2, 3, 4].map(|column| inked(&raster, column, row) > 100);
    assert_eq!(row(0), [false; 5]);
    assert_eq!(row(1), [false, true, true, true, false]);
    assert_eq!(row(2), [false; 5]);
    let stem = |column: u32| raster.pixel(column * 60 + 51, 34).unwrap()[0];
    assert!(stem(3) < 160 && stem(2) > 220);
}

#[test]
fn a_heading_at_the_right_ends_before_its_button() {
    let drawn = |value: Value, h: HAlign, change: fn(&mut Style)| {
        let book = view(|book| {
            let mut style = Style::default();
            style.align.h = h;
            change(&mut style);
            let style = book.styles.intern(style);
            let sheet = plain(book);
            sheet.set_value(at("B2"), value);
            text(sheet, "A2", "x");
            sheet.set_style(at("B2"), style);
            sheet.autofilter = Some(AutoFilter {
                range: range("B2:B9"),
                criteria: Vec::new(),
            });
        });
        first_tile(&book)
    };
    let as_is: fn(&mut Style) = |_| {};
    let words = |words: &str, h: HAlign| drawn(Value::text(words), h, as_is);
    for h in [HAlign::Right, HAlign::Center] {
        let one = words("Quarter 1", h);
        assert!(one != words("Quarter 4", h), "{h:?}");
        assert_eq!(inked(&one, 2, 1), 0, "{h:?}");
    }
    assert_ne!(words("Q1", HAlign::Right), words("Q4", HAlign::Right));
    let short = |h: HAlign| {
        (60..104)
            .filter(|x| (22..38).any(|y| words("Q4", h).pixel(*x, y).unwrap()[0] < 110))
            .min()
    };
    assert!(short(HAlign::Center).unwrap() > 78);
    let number = |number: f64, change| drawn(Value::Number(number), HAlign::General, change);
    assert_ne!(number(2021.0, as_is), number(2024.0, as_is));
    let whole: fn(&mut Style) = |style| style.num_fmt = NumFmt::new("0");
    assert_ne!(number(1_000_000.0, whole), number(2_000_000.0, whole));
    let shrunk: fn(&mut Style) = |style| style.align.shrink = true;
    assert_ne!(number(1_000_001.0, shrunk), number(1_000_004.0, shrunk));
    let wrapped: fn(&mut Style) = |style| style.align.wrap = true;
    let last = |words: &str| drawn(Value::text(words), HAlign::Right, wrapped);
    assert_ne!(last("Quarter 1"), last("Quarter 4"));
}

#[test]
fn a_note_marks_the_corner_of_its_cell() {
    let corner = |threaded: bool| {
        let book = view(|book| {
            let sheet = plain(book);
            sheet.merges.push(range("B2:C3"));
            let comment: Comment = serde_json::from_value(serde_json::json!({
                "author": "", "text": "", "replies": [], "resolved": false,
                "visible": false, "threaded": threaded
            }))
            .unwrap();
            sheet.comments.insert(at("B2"), comment);
        });
        let raster = first_tile(&book);
        assert!(inked(&raster, 1, 1) == 0 && inked(&raster, 2, 1) < 30);
        raster.pixel(178, 21).unwrap()
    };
    assert_eq!(corner(false), [0xD8, 0x1E, 0x1E, 255]);
    assert_eq!(corner(true), [0x7B, 0x3F, 0xB5, 255]);
}
