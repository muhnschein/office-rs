// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use gridcraft_engine::model::{Fill, Gradient, PatternType};

const RED: Color = Color::Rgb(0xFF0000);
const BLUE: Color = Color::Rgb(0x0000FF);

fn fill(book: &mut Workbook, cell: &str, fill: Fill) {
    let style = book.styles.intern(Style {
        fill,
        ..Style::default()
    });
    sheet(book).set_style(at(cell), style);
}

fn filled(pattern: PatternType) -> BookView {
    view(|book| {
        let sheet = sheet(book);
        sheet.default_col_width = 64.0;
        sheet.default_row_height = 32.0;
        let (fg, bg) = (RED, BLUE);
        fill(book, "A1", Fill { pattern, fg, bg });
    })
}

fn pixels(raster: &Raster, width: u32, height: u32) -> Vec<[u8; 4]> {
    let all = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    all.map(|(x, y)| raster.pixel(x, y).unwrap()).collect()
}

#[test]
fn neighbouring_fills_meet_without_a_seam_or_a_grid_line() {
    let book = view(|book| {
        let sheet = sheet(book);
        sheet.default_col_width = 37.3;
        sheet.default_row_height = 15.7;
        for column in ["B", "C", "D", "E", "F", "G", "H", "I", "J"] {
            for row in 2..30 {
                let colour = if row < 16 { RED } else { BLUE };
                fill(book, &format!("{column}{row}"), Fill::solid(colour));
            }
        }
    });
    for zoom in [1.37, 2.11] {
        let raster = book.paint(0, zoom, &Tile { column: 0, row: 0 }.area());
        let start = ((37.3 * zoom).ceil() as u32 + 1, (15.7 * zoom).ceil() as u32 + 1);
        let end = |size: f64| ((size * zoom).floor() as u32 - 1).min(TILE);
        let (right, bottom) = (end(10.0 * 37.3), end(29.0 * 15.7));
        let odd = (start.0..right)
            .flat_map(|x| (start.1..bottom).map(move |y| (x, y)))
            .map(|(x, y)| raster.pixel(x, y).unwrap())
            .filter(|pixel| ![[255, 0, 0, 255], [0, 0, 255, 255]].contains(pixel))
            .count();
        assert_eq!(odd, 0, "at {zoom}");
        assert_eq!(whole_equals_tiles(&book, zoom), 0, "at {zoom}");
    }
}

#[test]
fn no_grid_line_crosses_a_merged_area() {
    let grey = |merged: bool| {
        let book = view(|book| {
            let sheet = sheet(book);
            sheet.default_col_width = 64.0;
            sheet.default_row_height = 32.0;
            if merged {
                sheet.merges.push(range("A1:C3"));
            }
        });
        let raster = book.paint(0, 1.5, &Tile { column: 0, row: 0 }.area());
        let inside = pixels(&raster, 3 * 96 - 2, 3 * 48 - 2);
        inside.iter().filter(|pixel| **pixel != [255; 4]).count()
    };
    assert_eq!(grey(true), 0);
    assert!(grey(false) > 500);
}

#[test]
fn patterns_are_as_dark_as_they_say() {
    use PatternType::*;
    for (pattern, percent) in [
        (Gray75, 75),
        (Gray50, 50),
        (Gray25, 25),
        (Gray125, 12),
        (Gray0625, 6),
        (DarkHorizontal, 50),
        (DarkVertical, 50),
        (DarkDown, 50),
        (DarkUp, 50),
        (DarkGrid, 50),
        (DarkTrellis, 75),
        (LightHorizontal, 25),
        (LightVertical, 25),
        (LightDown, 25),
        (LightUp, 25),
        (LightGrid, 44),
        (LightTrellis, 38),
    ] {
        let raster = filled(pattern).paint(0, 1.0, &Tile { column: 0, row: 0 }.area());
        let cell = pixels(&raster, 64, 32);
        let red: u32 = cell.iter().map(|pixel| u32::from(pixel[0])).sum();
        let share = red * 100 / (255 * 64 * 32);
        assert!(share.abs_diff(percent) <= 1, "{pattern:?} {share}");
    }
}

#[test]
fn hatches_run_on_across_tiles() {
    use PatternType::*;
    for pattern in [DarkDown, LightUp, LightTrellis, DarkHorizontal, LightGrid] {
        let book = view(|book| {
            sheet(book).default_col_width = 2000.0;
            sheet(book).default_row_height = 2000.0;
            let (fg, bg) = (RED, BLUE);
            fill(book, "A1", Fill { pattern, fg, bg });
        });
        for zoom in [1.6, 3.0] {
            assert_eq!(whole_equals_tiles(&book, zoom), 0, "{pattern:?} at {zoom}");
        }
    }
}

#[test]
fn gradients_run_the_way_they_say() {
    let corners = |run: Gradient| {
        let raster = filled(PatternType::Gradient(run)).paint(0, 1.0, &Tile { column: 0, row: 0 }.area());
        [(1, 1), (62, 1), (1, 30), (62, 30), (32, 16)].map(|(x, y)| {
            let [red, _, blue, _] = raster.pixel(x, y).unwrap();
            match (red, blue) {
                (200.., _) => 'r',
                (_, 200..) => 'b',
                _ => '-',
            }
        })
    };
    let linear = |degree: u16, mirrored: bool| corners(Gradient::Linear { degree, mirrored });
    assert_eq!(linear(0, false), ['r', 'b', 'r', 'b', '-']);
    assert_eq!(linear(90, false), ['r', 'r', 'b', 'b', '-']);
    assert_eq!(linear(180, false), ['b', 'r', 'b', 'r', '-']);
    assert_eq!(linear(0, true), ['r', 'r', 'r', 'r', 'b']);
    let from = |left: u8, top: u8| corners(Gradient::From { left, top });
    assert_eq!(from(50, 50), ['b', 'b', 'b', 'b', 'r']);
    assert_eq!(from(0, 0), ['r', 'b', 'b', 'b', '-']);
}

#[test]
fn a_gradient_survives_opening_and_saving() {
    for run in [
        Gradient::Linear {
            degree: 45,
            mirrored: false,
        },
        Gradient::Linear {
            degree: 90,
            mirrored: true,
        },
        Gradient::From { left: 50, top: 25 },
    ] {
        let kept = Fill {
            pattern: PatternType::Gradient(run),
            fg: RED,
            bg: Color::Theme(4, 400),
        };
        let mut book = Workbook::new();
        fill(&mut book, "B2", kept);
        let bytes = gridcraft_engine::io::save_bytes(&book, "a.xlsx").unwrap();
        let (opened, _) = gridcraft_engine::io::open_bytes("a.xlsx", &bytes).unwrap();
        let style = opened.sheet(0).unwrap().style_id(at("B2"));
        assert_eq!(opened.styles.get(style).fill, kept);
    }
}

#[test]
fn of_merged_areas_that_overlap_one_is_painted() {
    let painted = |merges: &[&str], zoom: f64| {
        let book = view(|book| {
            for merge in merges {
                sheet(book).merges.push(range(merge));
            }
            fill(book, "A1", Fill::solid(BLUE));
            fill(book, "B2", Fill::solid(RED));
        });
        assert_eq!(whole_equals_tiles(&book, zoom), 0, "{merges:?}");
        book.paint(0, zoom, &Area::new(0.0, 0.0, 600.0, 600.0))
    };
    let outer = ["A1:T60"];
    for (merges, zoom) in [
        (["A1:T60", "B2:R50"], 1.0),
        (["B2:R50", "A1:T60"], 1.0),
        (["B2:Z90", "A1:T60"], 2.0),
    ] {
        assert!(painted(&merges, zoom) == painted(&outer, zoom), "{merges:?}");
    }
    let beside = ["A1:B2", "C1:D9", "A3:B9", "C10:C11", "A10:B10", "D10:F12"].map(range);
    let sorted = |mut merges: Vec<RangeRef>| {
        merges.sort_by_key(|merge| (merge.start.row, merge.start.col));
        merges
    };
    assert_eq!(apart(&beside), sorted(beside.to_vec()));
    let crowd: Vec<RangeRef> = (1..2000).map(|row| range(&format!("A1:B{row}"))).collect();
    assert_eq!(apart(&crowd), crowd[..1]);
}
