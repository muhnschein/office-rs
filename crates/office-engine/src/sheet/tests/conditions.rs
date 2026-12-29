// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use crate::sheet::icons::Icon;
use gridcraft_engine::model::{CfRule, CfValueKind, CondFormat, NumFmt, Underline, VAlign};

const BLUE: [u8; 4] = [0, 0, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const EVERY_SET: [&str; 20] = [
    "3Arrows",
    "3ArrowsGray",
    "3Flags",
    "3TrafficLights1",
    "3TrafficLights2",
    "3Signs",
    "3Symbols",
    "3Symbols2",
    "3Stars",
    "3Triangles",
    "4Arrows",
    "4ArrowsGray",
    "4RedToBlack",
    "4Rating",
    "4TrafficLights",
    "5Arrows",
    "5ArrowsGray",
    "5Rating",
    "5Quarters",
    "5Boxes",
];

fn rule(book: &mut Workbook, cells: &str, rule: CfRule) {
    let cond_formats = &mut sheet(book).cond_formats;
    cond_formats.push(CondFormat {
        ranges: vec![range(cells)],
        rule,
        priority: 1,
        stop_if_true: false,
    });
}

fn numbers(book: &mut Workbook, values: &[f64]) {
    let sheet = sheet(book);
    sheet.show_gridlines = false;
    sheet.default_col_width = 104.0;
    sheet.default_row_height = 20.0;
    for (row, value) in (0..).zip(values) {
        sheet.set_value(CellRef::new(row, 0), Value::Number(*value));
    }
}

fn look(book: &BookView, cell: &str) -> Look {
    let sheet = book.book.sheet(0).unwrap();
    Look::of(&book.book, 0, sheet, at(cell), &mut CfCache::new())
}

fn bars(gradient: bool, values: &[f64]) -> Raster {
    let book = view(|book| {
        numbers(book, values);
        let bar = CfRule::DataBar {
            min: CfValueKind::Min,
            max: CfValueKind::Max,
            color: Color::rgb(0, 0, 255),
            gradient,
            show_value: false,
        };
        rule(book, "A1:A9", bar);
    });
    book.paint(0, 1.0, &Tile { column: 0, row: 0 }.area())
}

fn across(raster: &Raster, y: u32, colour: [u8; 4]) -> Option<(u32, u32)> {
    let mut hits = (0..104).filter(|x| raster.pixel(*x, y) == Some(colour));
    let first = hits.next()?;
    Some((first, hits.next_back().unwrap_or(first)))
}

#[test]
fn everything_a_conditional_style_states_is_shown() {
    let book = view(|book| {
        numbers(book, &[1.0]);
        let thin = BorderLine::thin();
        let mut own = Style::default();
        own.font.bold = true;
        own.font.italic = true;
        own.borders.top = thin;
        let own = book.styles.intern(own);
        sheet(book).set_style(at("A1"), own);
        let mut stated = Style {
            num_fmt: NumFmt::new("0.00"),
            ..Style::default()
        };
        stated.font.strike = true;
        stated.font.underline = Underline::Double;
        stated.dxf_stated.bold = true;
        stated.borders.bottom = thin;
        let style = Box::new(stated);
        rule(book, "A1", CfRule::NoBlanks { style });
    });
    let style = look(&book, "A1").style;
    assert_eq!(style.num_fmt.as_str(), "0.00");
    assert_eq!(
        (
            style.font.bold,
            style.font.italic,
            style.font.strike,
            style.font.underline
        ),
        (false, true, true, Underline::Double)
    );
    let lines = style.borders;
    assert!(!lines.top.is_none() && !lines.bottom.is_none() && lines.left.is_none());
}

#[test]
fn a_conditional_style_can_turn_marks_off() {
    let book = view(|book| {
        numbers(book, &[1.0]);
        let mut own = Style::default();
        own.font.strike = true;
        own.font.italic = true;
        own.font.underline = Underline::Single;
        let own = book.styles.intern(own);
        sheet(book).set_style(at("A1"), own);
        let mut stated = Style::default();
        stated.dxf_stated.italic = true;
        stated.dxf_stated.strike = true;
        stated.dxf_stated.underline = true;
        let style = Box::new(stated);
        rule(book, "A1", CfRule::NoBlanks { style });
    });
    let font = look(&book, "A1").style.font;
    assert_eq!(
        (font.italic, font.strike, font.underline),
        (false, false, Underline::None)
    );
}

#[test]
fn bars_below_zero_run_left_from_the_axis_in_red() {
    let raster = bars(false, &[-50.0, 50.0, -25.0]);
    assert_eq!(across(&raster, 10, BLUE), None);
    assert_eq!(across(&raster, 10, RED), Some((2, 51)));
    assert_eq!(across(&raster, 30, RED), None);
    assert_eq!(across(&raster, 30, BLUE), Some((53, 101)));
    assert_eq!(across(&raster, 50, RED), Some((27, 51)));
}

#[test]
fn bars_fade_only_when_the_rule_says_so() {
    let (solid, faded) = (bars(false, &[10.0, 0.0]), bars(true, &[10.0, 0.0]));
    assert_eq!(across(&solid, 10, BLUE), Some((2, 101)));
    let blue_over = |x: u32| faded.pixel(x, 10).unwrap()[0];
    assert!(blue_over(4) < 20 && (100..160).contains(&blue_over(60)) && blue_over(98) > 190);
}

fn icon_book(show_value: bool, align: HAlign) -> BookView {
    view(|book| {
        numbers(book, &[1.0, 2.0, 3.0]);
        let mut style = Style::default();
        style.align.h = align;
        style.align.v = VAlign::Center;
        let style = book.styles.intern(style);
        for cell in ["A1", "A2", "A3"] {
            sheet(book).set_style(at(cell), style);
        }
        let icons = CfRule::IconSet {
            set: "3TrafficLights1".to_owned(),
            thresholds: Vec::new(),
            reverse: false,
            show_value,
        };
        rule(book, "A1:A3", icons);
    })
}

fn columns_inked(book: &BookView) -> Vec<u32> {
    let raster = book.paint(0, 1.0, &Tile { column: 0, row: 0 }.area());
    let inked = |x: &u32| (0..20).any(|y| raster.pixel(*x, y).unwrap() != [255; 4]);
    (0..104).filter(inked).collect()
}

#[test]
fn icons_stand_at_the_left_beside_the_number_or_alone() {
    let both = columns_inked(&icon_book(true, HAlign::General));
    assert!(both[0] < 5 && both[both.len() - 1] > 90);
    let alone = columns_inked(&icon_book(false, HAlign::General));
    assert!(alone[0] < 5 && (12..20).contains(&alone[alone.len() - 1]));
    let centred = columns_inked(&icon_book(false, HAlign::Center));
    assert!(centred[0] > 40 && centred[centred.len() - 1] < 64);
    let right = columns_inked(&icon_book(false, HAlign::Right));
    assert!(right[0] > 80);
}

#[test]
fn only_a_cell_with_an_icon_gives_up_room() {
    let book = icon_book(true, HAlign::General);
    let room = |name: &str| {
        let cell = Cell {
            at: at(name),
            rect: Rect::new(0.0, 0.0, 104.0, 20.0),
            look: look(&book, name),
            merged: false,
        };
        cell.icon_room()
    };
    assert_eq!(room("B1"), 0.0);
    assert!((14.0..20.0).contains(&room("A1")));
}

#[test]
fn every_icon_of_every_set_looks_different() {
    for set in EVERY_SET {
        let count = usize::from(set.as_bytes()[0] - b'0');
        let pictures: std::collections::HashSet<Vec<u8>> = (0..count)
            .map(|index| {
                let set = set.to_owned();
                let mut ink = Ink::new(64, 64, Affine::IDENTITY);
                Icon { set, index }.paint(&mut ink, Rect::new(0.0, 0.0, 64.0, 64.0));
                ink.finish().rgba
            })
            .collect();
        assert_eq!(pictures.len(), count, "{set}");
    }
}

#[test]
fn an_icon_beyond_its_set_or_of_an_unknown_set_is_still_drawn() {
    for (set, index) in [("5Boxes", 99), ("", 7), ("9Bogus", 4), ("3Stars", usize::MAX)] {
        let set = set.to_owned();
        let mut ink = Ink::new(16, 16, Affine::IDENTITY);
        Icon { set, index }.paint(&mut ink, Rect::new(0.0, 0.0, 16.0, 16.0));
        assert!(ink.finish().rgba.iter().any(|value| *value > 0));
    }
}

#[test]
fn zeros_vanish_when_the_sheet_hides_them() {
    let inked = |show: bool, value: Value, format: &str| {
        let book = view(|book| {
            let style = book.styles.intern(Style {
                num_fmt: NumFmt::new(format),
                ..Style::default()
            });
            numbers(book, &[]);
            let sheet = sheet(book);
            sheet.show_zeros = show;
            sheet.set_value(at("A1"), value);
            sheet.set_style(at("A1"), style);
        });
        !columns_inked(&book).is_empty()
    };
    for format in ["General", "0.00", "#,##0 \"x\""] {
        assert!(inked(true, Value::Number(0.0), format));
        assert!(!inked(false, Value::Number(0.0), format));
        assert!(inked(false, Value::Number(0.4), format));
    }
    assert!(inked(false, Value::Text("0".into()), "General"));
}
