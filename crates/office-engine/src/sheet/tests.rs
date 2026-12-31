// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::arithmetic_side_effects)]
use super::ink::Font;
use super::*;
use craft_opc::{zip_entries, Limits, Package};
use gridcraft_engine::model::{
    BorderLine, BorderStyle, Color, EquationCache, HAlign, ShapeFormat, ShapeKind, Style,
};
use office_core::tiles::{Tile, TILE};

mod borders;
mod conditions;
mod grounds;
mod marks;
mod words;

const SIDE: f64 = TILE as f64;

fn view(fill: impl FnOnce(&mut Workbook)) -> BookView {
    let mut book = Workbook::new();
    fill(&mut book);
    BookView::new(Arc::new(book), 1024)
}

fn reopened(book: &Workbook, change: impl Fn(&str, String) -> String) -> BookView {
    let bytes = gridcraft_engine::io::save_bytes(book, "book.xlsx").unwrap();
    let package = Package::open(&bytes, &Limits::new(100, 1 << 20, 1 << 20)).unwrap();
    let part = |name: &str| {
        let part = String::from_utf8(package.get(name).unwrap().to_vec()).unwrap();
        change(name, part).into_bytes()
    };
    let parts: Vec<_> = package
        .names()
        .map(|name| (name.to_owned(), part(name)))
        .collect();
    let bytes = zip_entries(&parts).unwrap();
    let book = gridcraft_engine::io::open_bytes("book.xlsx", &bytes).unwrap().0;
    BookView::new(Arc::new(book), 1024)
}

fn look(book: &BookView, cell: &str) -> Look {
    let sheet = book.book.sheet(0).unwrap();
    Look::of(&book.book, 0, sheet, at(cell), &mut CfCache::new())
}

fn sheet(book: &mut Workbook) -> &mut Sheet {
    book.sheet_mut(0).unwrap()
}

fn at(name: &str) -> CellRef {
    range(name).start
}

fn range(name: &str) -> RangeRef {
    RangeRef::parse(name).unwrap()
}

fn text(sheet: &mut Sheet, cell: &str, text: &str) {
    sheet.set_value(at(cell), Value::Text(text.into()));
}

fn shape(text: &str, rotation: f32, anchor: Anchor) -> Shape {
    Shape {
        id: 1,
        kind: ShapeKind::Rectangle,
        anchor,
        fill: Color::rgb(255, 0, 0),
        line: Color::Auto,
        text: text.to_owned(),
        format: ShapeFormat::default(),
        rotation,
        math: EquationCache::default(),
    }
}

fn whole_equals_tiles(view: &BookView, zoom: f64) -> usize {
    let side = 2 * TILE;
    let whole = view.paint(0, zoom, &Area::new(0.0, 0.0, 2.0 * SIDE, 2.0 * SIDE));
    let mut different = 0;
    for (column, row) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let tile = view.paint(0, zoom, &Tile { column, row }.area());
        for (x, y) in (0..TILE).flat_map(|y| (0..TILE).map(move |x| (x, y))) {
            let (there, here) = (whole.pixel(column * TILE + x, row * TILE + y), tile.pixel(x, y));
            let far = there
                .unwrap()
                .iter()
                .zip(here.unwrap())
                .any(|(a, b)| a.abs_diff(b) > 40);
            different += usize::from(far);
        }
    }
    assert_eq!((whole.width, whole.height), (side, side));
    different
}

fn red_in(raster: &Raster) -> usize {
    raster
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 200 && p[1] < 60)
        .count()
}

#[test]
fn a_label_over_merged_rows_stays_in_its_cell_in_every_tile() {
    let book = view(|book| {
        let sheet = sheet(book);
        text(sheet, "A1", &"A label far too long for its column ".repeat(6));
        sheet.merges.push(range("A1:A3"));
        text(sheet, "B2", "");
        sheet.default_col_width = 175.0;
    });
    assert_eq!(whole_equals_tiles(&book, 2.0), 0);
    let beside = book.paint(0, 2.0, &Area::new(360.0, 0.0, 300.0, 60.0));
    assert!(beside.rgba.as_chunks::<4>().0.iter().all(|pixel| pixel[0] > 200));
}

#[test]
fn text_beside_a_far_merge_stops_at_it() {
    let book = view(|book| {
        let sheet = sheet(book);
        text(sheet, "A1", &"Long remark ".repeat(40));
        sheet.merges.push(range("H1:I2"));
        sheet.default_col_width = 64.0;
    });
    let beside = book.paint(0, 2.0, &Area::new(7.0 * 128.0, 0.0, 256.0, 40.0));
    let ink = |from: u32| {
        (from..256)
            .flat_map(|x| (2..36).map(move |y| (x, y)))
            .any(|(x, y)| beside.pixel(x, y).unwrap()[0] < 60)
    };
    assert!(!ink(2));
    let before = book.paint(0, 2.0, &Area::new(6.0 * 128.0, 0.0, 128.0, 40.0));
    assert!((0..128).any(|x| (2..36).any(|y| before.pixel(x, y).unwrap()[0] < 60)));
}

#[test]
fn thick_borders_cross_the_edge_of_a_tile_whole() {
    let book = view(|book| {
        let mut style = Style::default();
        let thick = BorderLine {
            style: BorderStyle::Thick,
            color: Color::Auto,
        };
        style.borders.bottom = thick;
        style.borders.right = thick;
        let style = book.styles.intern(style);
        let sheet = sheet(book);
        sheet.default_row_height = 32.0;
        sheet.default_col_width = 64.0;
        sheet.set_style(at("D8"), style);
    });
    assert_eq!(whole_equals_tiles(&book, 2.0), 0);
    let below = book.paint(0, 2.0, &Tile { column: 0, row: 1 }.area());
    assert!(below.pixel(450, 0).unwrap()[0] < 60);
}

#[test]
fn a_turned_shape_is_drawn_in_every_tile_it_reaches() {
    let anchor = Anchor {
        dx: 60.0,
        dy: 400.0,
        width: 400.0,
        height: 40.0,
        ..Anchor::default()
    };
    let turned = view(|book| sheet(book).shapes.push(shape("Upright", 90.0, anchor)));
    assert_eq!(whole_equals_tiles(&turned, 1.0), 0);
    assert!(red_in(&turned.paint(0, 1.0, &Tile { column: 0, row: 1 }.area())) > 4000);
    let odd = Anchor {
        width: f32::NAN,
        ..anchor
    };
    let odd = view(|book| sheet(book).shapes.push(shape("", 0.0, odd)));
    assert_eq!(red_in(&odd.paint(0, 2.0, &Tile { column: 0, row: 0 }.area())), 0);
}

#[test]
fn text_in_a_shape_wraps_and_stays_inside() {
    let anchor = Anchor {
        dx: 100.0,
        dy: 100.0,
        width: 90.0,
        height: 60.0,
        ..Anchor::default()
    };
    let words = "many words that need several lines ".repeat(9);
    let long = view(|book| sheet(book).shapes.push(shape(&words, 0.0, anchor)));
    let empty = view(|book| sheet(book).shapes.push(shape("", 0.0, anchor)));
    let everything = Area::new(0.0, 0.0, 2.0 * SIDE, 2.0 * SIDE);
    let (long, empty) = (long.paint(0, 2.0, &everything), empty.paint(0, 2.0, &everything));
    let differs = |x: u32, y: u32| long.pixel(x, y) != empty.pixel(x, y);
    let all = || (0..2 * TILE).flat_map(|y| (0..2 * TILE).map(move |x| (x, y)));
    let inside = |(x, y): &(u32, u32)| (200..380).contains(x) && (200..320).contains(y);
    assert_eq!(
        all()
            .filter(|p| !inside(p))
            .filter(|(x, y)| differs(*x, *y))
            .count(),
        0
    );
    let rows: Vec<bool> = (200..320).map(|y| (200..380).any(|x| differs(x, y))).collect();
    assert!(rows.iter().filter(|ink| **ink).count() > 60);
}

#[test]
fn lines_too_thin_to_see_are_widened() {
    let book = view(|book| {
        let sheet = sheet(book);
        sheet.default_row_height = 0.0001;
        sheet.set_value(at("A1048576"), Value::Number(1.0));
        for row in 0..50 {
            sheet.rows.insert(
                row,
                LineInfo {
                    size: Some(if row == 3 { 20.0 } else { 0.5 }),
                    ..LineInfo::default()
                },
            );
        }
    });
    let rows = book.rows(0, 0.0, 1500.0);
    assert_eq!(rows.len(), 1482);
    assert_eq!((rows[0].size, rows[3].size, rows[60].size), (1.0, 20.0, 1.0));
    let raster = book.paint(0, 1.0, &Tile { column: 0, row: 0 }.area());
    assert_eq!((raster.width, raster.height), (TILE, TILE));
}

#[test]
fn hidden_lines_stay_hidden() {
    let book = view(|book| {
        let sheet = sheet(book);
        let hidden = LineInfo {
            hidden: true,
            ..LineInfo::default()
        };
        sheet.cols.insert(1, hidden);
        sheet.cols.insert(
            3,
            LineInfo {
                size: Some(0.0),
                ..LineInfo::default()
            },
        );
    });
    let names: Vec<String> = book
        .columns(0, 0.0, 250.0)
        .into_iter()
        .map(|line| line.name)
        .collect();
    assert_eq!(names[..3], ["A", "C", "E"]);
}

#[test]
fn text_reaching_left_into_a_tile_stops_at_a_merge() {
    let book = view(|book| {
        let mut style = Style::default();
        style.align.h = HAlign::Right;
        let style = book.styles.intern(style);
        let sheet = sheet(book);
        sheet.default_col_width = 8.0;
        text(sheet, "CZ1", &"Long remark ".repeat(200));
        sheet.set_style(at("CZ1"), style);
        sheet.merges.push(range("BZ1:CA2"));
    });
    let dark = |x: f64| {
        let part = book.paint(0, 2.0, &Area::new(x, 0.0, 64.0, 30.0));
        part.rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[0] < 60)
    };
    assert!(dark(103.0 * 16.0 - 80.0));
    assert!(!dark(62.0 * 16.0));
}

#[test]
fn a_thick_outline_reaches_into_the_next_tile() {
    let anchor = Anchor {
        dx: 40.0,
        dy: 40.0,
        width: 210.0,
        height: 60.0,
        ..Anchor::default()
    };
    let mut framed = shape("", 0.0, anchor);
    framed.line = Color::rgb(0, 0, 0);
    framed.format.line_width_pt = Some(30.0);
    let book = view(|book| sheet(book).shapes.push(framed));
    let beside = book.paint(0, 2.0, &Tile { column: 1, row: 0 }.area());
    assert!(beside.pixel(5, 140).unwrap()[0] < 60);
}

#[test]
fn a_wrapped_line_in_a_shape_is_centred_without_its_space() {
    let font = Font {
        family: "Calibri",
        size: 11.0 * row::PIXELS_PER_POINT,
        bold: false,
        italic: false,
    };
    let anchor = Anchor {
        width: numbers::single(ink::Line::set("aaaaaaa        bbbbbbb", &font, 99).width) + 6.0,
        height: 60.0,
        ..Anchor::default()
    };
    let picture = |words: &str| {
        let book = view(|book| sheet(book).shapes.push(shape(words, 0.0, anchor)));
        book.paint(0, 2.0, &Tile { column: 0, row: 0 }.area())
    };
    assert_eq!(picture("aaaaaaa        bbbbbbb"), picture("aaaaaaa\nbbbbbbb"));
    assert_ne!(picture("aaaaaaa"), picture("aaaaaaa\nbbbbbbb"));
}

#[test]
fn drawing_can_stop_twice_at_every_cell() {
    let book = view(|_| {});
    let lines = |lines: Vec<Line>| u64::try_from(lines.len()).unwrap();
    let cells = lines(book.columns(0, 0.0, SIDE)) * lines(book.rows(0, 0.0, SIDE));
    let points = stop::testing::points(|| drop(book.paint(0, 1.0, &Area::new(0.0, 0.0, SIDE, SIDE))));
    assert!(cells > 10, "{cells}");
    assert!(points >= 2 * cells, "{points} for {cells} cells");
}
