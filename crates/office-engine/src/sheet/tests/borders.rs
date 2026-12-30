// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use crate::sheet::pens::Pen;
use gridcraft_engine::model::Borders;

const EVERY_STYLE: [BorderStyle; 13] = [
    BorderStyle::Hair,
    BorderStyle::Dotted,
    BorderStyle::DashDotDot,
    BorderStyle::DashDot,
    BorderStyle::Dashed,
    BorderStyle::Thin,
    BorderStyle::MediumDashDotDot,
    BorderStyle::MediumDashDot,
    BorderStyle::SlantDashDot,
    BorderStyle::MediumDashed,
    BorderStyle::Medium,
    BorderStyle::Double,
    BorderStyle::Thick,
];

fn line(style: BorderStyle, colour: Color) -> BorderLine {
    BorderLine { style, color: colour }
}

fn black(style: BorderStyle) -> BorderLine {
    line(style, Color::Auto)
}

fn all_round(line: BorderLine) -> Borders {
    Borders {
        left: line,
        right: line,
        top: line,
        bottom: line,
        ..Borders::default()
    }
}

fn border(book: &mut Workbook, cell: &str, borders: Borders) {
    let style = book.styles.intern(Style {
        borders,
        ..Style::default()
    });
    sheet(book).set_style(at(cell), style);
}

fn plain(book: &mut Workbook) {
    let sheet = sheet(book);
    sheet.show_gridlines = false;
    sheet.default_col_width = 40.0;
    sheet.default_row_height = 20.0;
}

fn first_tile(book: &BookView) -> Raster {
    book.paint(0, 1.0, &Tile { column: 0, row: 0 }.area())
}

fn dark(raster: &Raster, x: u32, y: u32) -> bool {
    raster.pixel(x, y).unwrap()[0] < 60
}

fn darkness_along(raster: &Raster, y: u32, from: u32, to: u32) -> String {
    (from..to)
        .map(|x| if dark(raster, x, y) { '#' } else { '.' })
        .collect()
}

#[test]
fn a_merged_area_takes_the_borders_of_the_cells_along_its_edges() {
    let book = view(|book| {
        plain(book);
        let medium = black(BorderStyle::Medium);
        let right = Borders {
            right: medium,
            ..Borders::default()
        };
        let bottom = Borders {
            bottom: medium,
            ..Borders::default()
        };
        border(book, "D3", right);
        border(book, "C4", bottom);
        border(book, "C3", all_round(medium));
        sheet(book).merges.push(range("B2:D4"));
    });
    let raster = first_tile(&book);
    let (right, bottom) = (4 * 40, 4 * 20);
    assert!(dark(&raster, right, 50) && !dark(&raster, right, 30) && !dark(&raster, right, 70));
    assert!(dark(&raster, 100, bottom) && !dark(&raster, 60, bottom) && !dark(&raster, 140, bottom));
    let inner = (45..155).flat_map(|x| (25..75).map(move |y| (x, y)));
    assert_eq!(inner.filter(|(x, y)| dark(&raster, *x, *y)).count(), 0);
}

#[test]
fn a_hidden_last_column_keeps_the_border_of_a_merged_area() {
    let book = view(|book| {
        plain(book);
        let right = Borders {
            right: black(BorderStyle::Medium),
            ..Borders::default()
        };
        border(book, "C2", right);
        let sheet = sheet(book);
        sheet.merges.push(range("B2:C2"));
        let hidden = LineInfo {
            hidden: true,
            ..LineInfo::default()
        };
        sheet.cols.insert(2, hidden);
    });
    assert!(dark(&first_tile(&book), 80, 30));
}

#[test]
fn only_the_edges_in_sight_of_a_huge_merge_are_looked_at() {
    let merge = range("A1:XFD1048576");
    let slots = |rows: std::ops::Range<u32>, columns: std::ops::Range<u32>| {
        Slots::new(rows.collect(), columns.collect(), &[merge])
    };
    let book = view(|book| sheet(book).merges.push(merge));
    let axes = &book.pages[0].axes;
    assert_eq!(slots(0..30, 0..8).merge_outlines(axes).len(), 30 + 8);
    assert_eq!(slots(500_000..500_030, 0..8).merge_outlines(axes).len(), 30);
    assert_eq!(slots(500_000..500_030, 9..17).merge_outlines(axes).len(), 0);
}

#[test]
fn a_border_far_down_a_huge_merge_is_drawn() {
    let book = view(|book| {
        plain(book);
        let right = Borders {
            right: black(BorderStyle::Medium),
            ..Borders::default()
        };
        border(book, "B900000", right);
        sheet(book).merges.push(range("A1:B1048576"));
    });
    let there = book.paint(0, 1.0, &Area::new(0.0, 899_999.0 * 20.0 - 20.0, 100.0, 60.0));
    let column: Vec<bool> = [10, 30, 50].map(|y| dark(&there, 80, y)).to_vec();
    assert_eq!(column, [false, true, false]);
}

#[test]
fn each_style_has_its_own_pattern() {
    let pattern = |style: BorderStyle| {
        let book = view(|book| {
            plain(book);
            for cell in ["B2", "C2"] {
                let top = Borders {
                    top: black(style),
                    ..Borders::default()
                };
                border(book, cell, top);
            }
        });
        darkness_along(&first_tile(&book), 19, 48, 84)
    };
    assert_eq!(
        pattern(BorderStyle::Dashed),
        "###.###.###.###.###.###.###.###.###."
    );
    assert_eq!(
        pattern(BorderStyle::Dotted),
        "##..##..##..##..##..##..##..##..##.."
    );
    assert_eq!(pattern(BorderStyle::Hair), "#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.");
    let seen: std::collections::HashSet<String> = EVERY_STYLE.map(pattern).into();
    let solid = "#".repeat(36);
    assert!(seen.contains(&solid));
    assert_eq!(seen.len(), 9);
}

#[test]
fn patterns_and_diagonals_stay_in_step_across_tiles() {
    for (style, zoom) in EVERY_STYLE.into_iter().zip([0.7, 1.37, 2.0].into_iter().cycle()) {
        let book = view(|book| {
            let mut borders = all_round(black(style));
            borders.diag_down = black(style);
            borders.diag_up = black(style);
            for row in 0..24 {
                for column in ["B", "C", "E", "F", "G"] {
                    border(book, &format!("{column}{}", 2 * row + 1), borders);
                }
            }
            border(book, "I2", borders);
            sheet(book).merges.push(range("I2:P70"));
        });
        assert_eq!(whole_equals_tiles(&book, zoom), 0, "{style:?} at {zoom}");
    }
}

#[test]
fn a_pattern_costs_nothing_out_of_sight() {
    let mut ink = Ink::new(512, 512, Affine::IDENTITY);
    ink.view = Affine::scale(1.0);
    let pen = Pen::of(BorderStyle::Hair, &Pixels::of(&ink));
    let far = pen.marks(20_000_000.0, 20_000_512.0, 0.0);
    assert_eq!(far.len(), 256);
    assert_eq!(far[0], (20_000_000.0, 20_000_001.0));
}

#[test]
fn double_borders_meet_at_their_corners_and_leave_the_gap_open() {
    let book = view(|book| {
        plain(book);
        for cell in ["B2", "C2", "B3", "C3"] {
            border(book, cell, all_round(black(BorderStyle::Double)));
        }
    });
    let raster = first_tile(&book);
    let square = |x: u32, y: u32| -> Vec<String> {
        (y - 3..y + 3)
            .map(|y| darkness_along(&raster, y, x - 3, x + 3))
            .collect()
    };
    assert_eq!(
        square(40, 20),
        ["......", ".#####", ".#....", ".#.###", ".#.#..", ".#.#.."]
    );
    assert_eq!(
        square(80, 40),
        [".#.#..", "##.###", "......", "##.###", ".#.#..", ".#.#.."]
    );
    assert_eq!(
        square(80, 20),
        ["......", "######", "......", "##.###", ".#.#..", ".#.#.."]
    );
}

#[test]
fn the_heavier_of_two_borders_on_one_edge_wins() {
    let shown = |left: BorderStyle, right: BorderStyle| {
        let book = view(|book| {
            plain(book);
            let own = Borders {
                right: line(left, Color::rgb(255, 0, 0)),
                ..Borders::default()
            };
            let next = Borders {
                left: line(right, Color::rgb(0, 0, 255)),
                ..Borders::default()
            };
            border(book, "B2", own);
            border(book, "C2", next);
        });
        let raster = first_tile(&book);
        let colours: Vec<[u8; 4]> = (76..84)
            .flat_map(|x| (20..40).map(move |y| (x, y)))
            .map(|(x, y)| raster.pixel(x, y).unwrap())
            .filter(|pixel| *pixel != [255; 4])
            .collect();
        let red = colours.iter().all(|pixel| *pixel == [255, 0, 0, 255]);
        let blue = colours.iter().all(|pixel| *pixel == [0, 0, 255, 255]);
        assert!(!colours.is_empty());
        (red, blue)
    };
    for pair in EVERY_STYLE.windows(2) {
        assert_eq!(shown(pair[0], pair[1]), (false, true), "{pair:?}");
        assert_eq!(shown(pair[1], pair[0]), (true, false), "{pair:?}");
    }
}

#[test]
fn diagonal_borders_run_from_corner_to_corner() {
    let drawn = |down: bool, up: bool| {
        let book = view(|book| {
            plain(book);
            let thin = |on: bool| black(if on { BorderStyle::Thin } else { BorderStyle::None });
            let slanted = Borders {
                diag_down: thin(down),
                diag_up: thin(up),
                ..Borders::default()
            };
            border(book, "B2", slanted);
        });
        let raster = first_tile(&book);
        let grey = |x: u32, y: u32| raster.pixel(x, y).unwrap()[0] < 200;
        (
            grey(44, 22) && grey(75, 37),
            grey(44, 37) && grey(75, 22),
            grey(60, 21),
        )
    };
    assert_eq!(drawn(true, false), (true, false, false));
    assert_eq!(drawn(false, true), (false, true, false));
    assert_eq!(drawn(true, true), (true, true, false));
}

#[test]
fn the_grid_does_not_show_in_the_gaps_of_a_border() {
    let book = view(|book| {
        plain(book);
        sheet(book).show_gridlines = true;
        border(book, "B2", all_round(black(BorderStyle::Dashed)));
    });
    let raster = first_tile(&book);
    let shades = |y: u32, from: u32, to: u32| -> std::collections::BTreeSet<u8> {
        (from..to).map(|x| raster.pixel(x, y).unwrap()[0]).collect()
    };
    assert_eq!(shades(19, 41, 78), [0, 255].into());
    assert_eq!(shades(19, 81, 118), [GRID_LINE[0]].into());
}

#[test]
fn absurd_sizes_neither_hang_nor_crash() {
    use gridcraft_engine::model::{Fill, Gradient, PatternType};
    for size in [1e15, 1e30, f32::MAX, f32::INFINITY, f32::NAN] {
        for pattern in [
            PatternType::LightUp,
            PatternType::Gradient(Gradient::From { left: 50, top: 50 }),
            PatternType::Gradient(Gradient::Linear {
                degree: 45,
                mirrored: true,
            }),
        ] {
            let book = view(|book| {
                let mut borders = all_round(black(BorderStyle::Dashed));
                borders.diag_down = black(BorderStyle::DashDot);
                borders.diag_up = black(BorderStyle::Double);
                let (fg, bg) = (Color::Auto, Color::rgb(255, 0, 0));
                let style = book.styles.intern(Style {
                    borders,
                    fill: Fill { pattern, fg, bg },
                    ..Style::default()
                });
                let sheet = sheet(book);
                sheet.set_style(at("A1"), style);
                let line = LineInfo {
                    size: Some(size),
                    ..LineInfo::default()
                };
                sheet.rows.insert(0, line);
                sheet.cols.insert(0, line);
            });
            let raster = book.paint(0, 2.0, &Tile { column: 0, row: 0 }.area());
            assert_eq!((raster.width, raster.height), (TILE, TILE));
        }
    }
}

#[test]
fn where_borders_cross_the_heavier_lies_on_top() {
    let (thick, thin) = (
        line(BorderStyle::Thick, Color::rgb(0, 0, 255)),
        line(BorderStyle::Thin, Color::rgb(255, 0, 0)),
    );
    for upright_is_thick in [true, false] {
        let book = view(|book| {
            plain(book);
            let (right, bottom) = if upright_is_thick {
                (thick, thin)
            } else {
                (thin, thick)
            };
            for cell in ["B2", "B3", "C2", "C3"] {
                let mut borders = Borders::default();
                if cell.starts_with('B') {
                    borders.right = right;
                }
                if cell.ends_with('2') {
                    borders.bottom = bottom;
                }
                border(book, cell, borders);
            }
        });
        assert_eq!(first_tile(&book).pixel(79, 39), Some([0, 0, 255, 255]));
    }
}
