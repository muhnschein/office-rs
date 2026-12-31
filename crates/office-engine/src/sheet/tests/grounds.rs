// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use gridcraft_engine::model::{
    Borders, Fill, Gradient, PatternType, Table, TableColumn, TotalsFn, Underline,
};

const RED: Color = Color::Rgb(0x00FF_0000);
const BLUE: Color = Color::Rgb(0x0000_00FF);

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
        let start = [37.3, 15.7].map(|size: f64| numbers::pixels((size * zoom).ceil()) + 1);
        let end = |size: f64| (numbers::pixels((size * zoom).floor()) - 1).min(TILE);
        let (right, bottom) = (end(10.0 * 37.3), end(29.0 * 15.7));
        let odd = (start[0]..right)
            .flat_map(|x| (start[1]..bottom).map(move |y| (x, y)))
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

const PARTS: [(&str, char); 13] = [
    ("wholeTable", '.'),
    ("firstColumnStripe", '1'),
    ("secondColumnStripe", '2'),
    ("firstRowStripe", 'a'),
    ("secondRowStripe", 'b'),
    ("lastColumn", 'L'),
    ("firstColumn", 'F'),
    ("headerRow", 'H'),
    ("totalRow", 'T'),
    ("firstHeaderCell", 'p'),
    ("lastHeaderCell", 'q'),
    ("firstTotalCell", 'x'),
    ("lastTotalCell", 'y'),
];

fn element(kind: &str, format: usize) -> String {
    format!(r#"<tableStyleElement type="{kind}" dxfId="{format}"/>"#)
}

fn stripe(kind: &str, format: usize, size: u32) -> String {
    format!(r#"<tableStyleElement type="{kind}" dxfId="{format}" size="{size}"/>"#)
}

fn table_book(
    formats: &str,
    elements: &str,
    change: impl FnOnce(&mut Table),
    own: Option<(&str, Style)>,
) -> BookView {
    let mut book = Workbook::new();
    if let Some((cell, style)) = own {
        let style = book.styles.intern(style);
        sheet(&mut book).set_style(at(cell), style);
    }
    let columns = ["one", "two", "three", "four", "five"].map(|name| TableColumn {
        name: name.to_owned(),
        totals: TotalsFn::None,
        totals_label: None,
        formula: None,
        unique_name: None,
        query_field_id: None,
        xml: None,
    });
    for (column, cell) in columns.iter().zip(["B2", "C2", "D2", "E2", "F2"]) {
        text(sheet(&mut book), cell, &column.name);
    }
    let mut table = Table {
        id: 1,
        name: "Table1".to_owned(),
        range: range("B2:F8"),
        header_row: true,
        totals_row: true,
        columns: columns.to_vec(),
        style: "Our own".to_owned(),
        banded_rows: false,
        banded_cols: false,
        first_col: false,
        last_col: false,
        filter_button: false,
        filter: Vec::new(),
        table_type: None,
        connection_id: None,
        query_table: None,
    };
    change(&mut table);
    sheet(&mut book).tables.push(table);
    let styles = format!(
        r#"<dxfs>{formats}</dxfs><tableStyles count="1"><tableStyle name="Our own">{elements}</tableStyle></tableStyles></styleSheet>"#
    );
    reopened(&book, |name, part| match (name, part.split_once("<dxfs")) {
        ("xl/styles.xml", Some((before, _))) => format!("{before}{styles}"),
        _ => part,
    })
}

fn rows(shown: impl Fn(&str) -> char) -> Vec<String> {
    let row = |row: u32| {
        ["B", "C", "D", "E", "F"]
            .map(|column| shown(&format!("{column}{row}")))
            .iter()
            .collect()
    };
    (2..=8).map(row).collect()
}

fn grounds(elements: &str, change: impl FnOnce(&mut Table)) -> Vec<String> {
    let ground = |part: usize| {
        format!(r#"<dxf><fill><patternFill><bgColor rgb="FF0000{part:02X}"/></patternFill></fill></dxf>"#)
    };
    let formats: String = (0..PARTS.len()).map(ground).collect();
    let book = table_book(&formats, elements, change, None);
    rows(|cell| {
        look(&book, cell)
            .fill
            .map_or(' ', |[_, _, part]| PARTS[usize::from(part)].1)
    })
}

#[test]
fn a_table_style_of_the_file_lays_its_parts_over_each_other_in_order() {
    let elements: String = (0..PARTS.len())
        .rev()
        .map(|part| match PARTS[part].0 {
            kind @ ("firstRowStripe" | "secondColumnStripe") => stripe(kind, part, 2),
            kind => element(kind, part),
        })
        .collect();
    let shown = |change: fn(&mut Table)| grounds(&elements, change);
    assert_eq!(
        shown(|_| {}),
        ["HHHHH", ".....", ".....", ".....", ".....", ".....", "TTTTT"]
    );
    assert_eq!(
        shown(|table| table.banded_cols = true),
        ["HHHHH", "12212", "12212", "12212", "12212", "12212", "TTTTT"]
    );
    assert_eq!(
        shown(|table| {
            table.banded_cols = true;
            table.banded_rows = true;
            table.first_col = true;
            table.last_col = true;
        }),
        ["pHHHq", "FaaaL", "FaaaL", "FbbbL", "FaaaL", "FaaaL", "xTTTy"]
    );
    assert_eq!(
        shown(|table| {
            table.header_row = false;
            table.totals_row = false;
            table.banded_rows = true;
        }),
        ["aaaaa", "aaaaa", "bbbbb", "aaaaa", "aaaaa", "bbbbb", "aaaaa"]
    );
}

#[test]
fn hostile_table_styles_cost_and_break_nothing() {
    let mut elements = stripe("firstRowStripe", 3, u32::MAX) + &stripe("secondRowStripe", 4, u32::MAX);
    elements += &stripe("firstColumnStripe", 1, 0);
    elements += &element("wholeTable", 99);
    elements += &element("nothingKnown", 0);
    elements += &element("headerRow", 7).repeat(5000);
    let change = |table: &mut Table| table.banded_rows = true;
    assert_eq!(
        grounds(&elements, change),
        ["HHHHH", "aaaaa", "aaaaa", "aaaaa", "aaaaa", "aaaaa", "     "]
    );
    let book = table_book("<dxf/>", &element("headerRow", 0).repeat(5000), change, None);
    let styles = book.book.preserved_table_styles.as_ref().unwrap();
    assert_eq!(styles.look("Our own").unwrap().parts.len(), 1);
}

#[test]
fn lines_of_a_table_style_run_around_and_inside_its_parts() {
    let border = |lines: &[(&str, &str)]| {
        let lines: String = lines
            .iter()
            .map(|(side, style)| format!(r#"<{side} style="{style}"/>"#))
            .collect::<Vec<_>>()
            .concat();
        format!("<dxf><border>{lines}</border></dxf>")
    };
    let formats = [
        border(&[
            ("left", "medium"),
            ("right", "medium"),
            ("top", "medium"),
            ("bottom", "medium"),
            ("vertical", "hair"),
            ("horizontal", "thin"),
        ]),
        border(&[("bottom", "thick")]),
        border(&[("top", "double")]),
        border(&[("top", "dotted"), ("horizontal", "dashed")]),
    ]
    .concat();
    let elements = [
        element("wholeTable", 0),
        element("headerRow", 1),
        element("totalRow", 2),
        stripe("firstRowStripe", 3, 2),
    ]
    .concat();
    let book = table_book(&formats, &elements, |table| table.banded_rows = true, None);
    let shown = |side: fn(&Borders) -> BorderLine| {
        rows(|cell| match side(&look(&book, cell).style.borders).style {
            BorderStyle::None => ' ',
            BorderStyle::Medium => 'm',
            BorderStyle::Hair => 'h',
            BorderStyle::Thin => 't',
            BorderStyle::Thick => 'K',
            BorderStyle::Double => 'd',
            BorderStyle::Dotted => 'o',
            BorderStyle::Dashed => 'a',
            _ => '?',
        })
    };
    let none = "     ";
    assert_eq!(
        shown(|lines| lines.top),
        ["mmmmm", none, none, none, none, none, "ddddd"]
    );
    assert_eq!(
        shown(|lines| lines.bottom),
        ["KKKKK", "aaaaa", "ttttt", "ooooo", "aaaaa", none, "mmmmm"]
    );
    assert_eq!(shown(|lines| lines.left), ["m    "; 7]);
    assert_eq!(shown(|lines| lines.right), ["hhhhm"; 7]);
}

#[test]
fn a_stripe_cut_short_by_the_end_of_the_table_ends_there() {
    let formats = r#"<dxf><border><bottom style="thick"/><right style="thick"/></border></dxf>"#;
    let elements = stripe("firstRowStripe", 0, 9) + &stripe("firstColumnStripe", 0, 9);
    let ends = |change: fn(&mut Table)| {
        let book = table_book(formats, &elements, change, None);
        ["C3", "F3", "C8", "F8"].map(|cell| {
            let lines = look(&book, cell).style.borders;
            (!lines.right.is_none(), !lines.bottom.is_none())
        })
    };
    let around = [(false, false), (true, false), (false, true), (true, true)];
    let rows = ends(|table| {
        table.totals_row = false;
        table.banded_rows = true;
    });
    let columns = ends(|table| {
        table.totals_row = false;
        table.banded_cols = true;
    });
    assert_eq!((rows, columns), (around, around));
}

#[test]
fn letters_follow_the_table_style_unless_the_cell_has_its_own_formatting() {
    let formats = [
        r#"<dxf><font><b/><strike/><color rgb="FF0000FF"/></font></dxf>"#,
        r#"<dxf><font><b val="0"/><i/><u/><color rgb="FFFF0000"/></font><fill><patternFill><bgColor rgb="FF0000FF"/></patternFill></fill></dxf>"#,
    ]
    .concat();
    let elements = element("wholeTable", 0) + &element("headerRow", 1);
    let mut own = Style {
        fill: Fill::solid(RED),
        ..Style::default()
    };
    own.font.color = BLUE;
    own.font.underline = Underline::Double;
    own.borders.bottom = BorderLine::thin();
    let book = table_book(&formats, &elements, |_| {}, Some(("C2", own)));
    let marks = |cell: &str| {
        let font = look(&book, cell).style.font;
        (font.color, font.bold, font.italic, font.strike, font.underline)
    };
    assert_eq!(marks("B2"), (RED, false, true, true, Underline::Single));
    assert_eq!(marks("B3"), (BLUE, true, false, true, Underline::None));
    assert_eq!(marks("C2"), (BLUE, false, true, true, Underline::Double));
    assert_eq!(look(&book, "B2").fill, Some([0, 0, 255]));
    let own = look(&book, "C2");
    assert_eq!(
        (own.fill, own.style.borders.bottom),
        (Some([255, 0, 0]), BorderLine::thin())
    );
}
