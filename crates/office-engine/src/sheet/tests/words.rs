// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::arithmetic_side_effects)]
use super::*;
use gridcraft_engine::core::CellError;
use gridcraft_engine::model::{
    Alignment, Cell, Fill, Font as Letters, Formula, NumFmt, Theme, VAlign, VertAlign,
};

const COLUMN: f32 = 60.0;
const ROW: f32 = 60.0;

fn styled(book: &mut Workbook, cell: &str, style: Style) {
    let style = book.styles.intern(style);
    sheet(book).set_style(at(cell), style);
}

fn aligned(align: Alignment) -> Style {
    Style {
        align,
        ..Style::default()
    }
}

fn number(sheet: &mut Sheet, cell: &str, number: f64) {
    sheet.set_value(at(cell), Value::Number(number));
}

fn bare(book: &mut Workbook) -> &mut Sheet {
    let sheet = sheet(book);
    sheet.show_gridlines = false;
    sheet.default_col_width = COLUMN;
    sheet.default_row_height = ROW;
    sheet
}

fn cell_of(book: &BookView, column: u32, row: u32) -> Raster {
    let (x, y) = (f64::from(column) * 120.0, f64::from(row) * 120.0);
    book.paint(0, 2.0, &Area::new(x, y, 120.0, 120.0))
}

fn dark(raster: &Raster) -> Vec<(u32, u32)> {
    let all = (0..raster.height).flat_map(|y| (0..raster.width).map(move |x| (x, y)));
    all.filter(|(x, y)| raster.pixel(*x, *y).unwrap()[1] < 110)
        .collect()
}

fn bounds(raster: &Raster) -> (u32, u32, u32, u32) {
    let ink = dark(raster);
    let side = |of: fn(&(u32, u32)) -> u32| {
        let all = || ink.iter().map(of);
        (all().min().unwrap(), all().max().unwrap())
    };
    let ((left, right), (top, bottom)) = (side(|p| p.0), side(|p| p.1));
    (left, top, right, bottom)
}

fn written(words: &str, align: Alignment) -> BookView {
    view(|book| {
        text(bare(book), "B1", words);
        styled(book, "B1", aligned(align));
    })
}

#[test]
fn numbers_show_in_columns_excel_fitted_to_them() {
    let shown = |value: f64, width: f32| {
        let book = view(|book| {
            let sheet = bare(book);
            sheet.default_col_width = width;
            number(sheet, "A1", value);
            let style = Style {
                num_fmt: NumFmt::new("0"),
                ..Style::default()
            };
            styled(book, "A1", style);
        });
        book.paint(0, 2.0, &Area::new(0.0, 0.0, f64::from(width) * 2.0, 120.0))
    };
    for digits in 3..=9 {
        let (low, high) = (10_f64.powi(digits - 1), 10_f64.powi(digits - 1) * 2.0);
        let width = f32::from(i16::try_from(digits * 7 + 5).unwrap());
        assert!(shown(low, width) != shown(high, width), "{digits} digits");
        assert!(
            shown(low, width - 8.0) == shown(high, width - 8.0),
            "{digits} digits"
        );
    }
}

#[test]
fn text_excel_fitted_beside_a_filled_cell_keeps_its_last_letter() {
    let words = "nnnnnnnnnn|";
    let font = Font {
        family: "Calibri",
        size: 11.0 * row::PIXELS_PER_POINT,
        bold: false,
        italic: false,
    };
    let long = numbers::single(ink::Line::set(words, &font, 99).width);
    let end = |width: f32| {
        let book = view(|book| {
            let sheet = bare(book);
            sheet.default_col_width = width;
            text(sheet, "A1", words);
            text(sheet, "B1", ".");
        });
        let raster = book.paint(0, 2.0, &Area::new(0.0, 0.0, f64::from(width) * 2.0, 120.0));
        let column = |x: u32| dark(&raster).iter().filter(|p| p.0 == x).count();
        (0..raster.width).map(column).max().unwrap()
    };
    let whole = end(200.0);
    assert_eq!(end((long * 0.945 + 5.0).round()), whole);
    assert!(end((long * 0.8 + 5.0).round()) < whole);
}

#[test]
fn an_accounting_sign_stands_at_the_left_of_the_cell() {
    let book = view(|book| {
        number(bare(book), "A1", 5.0);
        let mut style = Style {
            num_fmt: NumFmt::new("_(\"$\"* #,##0_)"),
            ..Style::default()
        };
        styled(book, "A1", style.clone());
        number(sheet(book), "A2", 5.0);
        style.num_fmt = NumFmt::new("\"$\"*-0");
        styled(book, "A2", style);
    });
    let ink = |row: u32| {
        let ink = dark(&cell_of(&book, 0, row));
        [0..40, 40..80, 80..120].map(|part| ink.iter().any(|p| part.contains(&p.0)))
    };
    assert_eq!(ink(0), [true, false, true]);
    assert_eq!(ink(1), [true, true, true]);
}

#[test]
fn upright_headings_are_whole_and_stand_where_asked() {
    let level = dark(&cell_of(&written("Heads", Alignment::default()), 1, 0)).len();
    for rotation in [90, -90] {
        let place = |v: VAlign, h: HAlign| {
            let book = written(
                "Heads",
                Alignment {
                    rotation,
                    v,
                    h,
                    ..Alignment::default()
                },
            );
            let raster = cell_of(&book, 1, 0);
            assert!(dark(&raster).len().abs_diff(level) < level / 4, "{rotation}");
            bounds(&raster)
        };
        let (left, top, right, bottom) = place(VAlign::Top, HAlign::Left);
        assert!(
            top < 12 && left < 16 && bottom - top > 2 * (right - left),
            "{rotation}"
        );
        let (left, _, right, bottom) = place(VAlign::Bottom, HAlign::Right);
        assert!(bottom > 106 && right > 100 && left > 60, "{rotation}");
        let (left, top, right, bottom) = place(VAlign::Center, HAlign::Center);
        assert!(
            (left + right).abs_diff(120) < 16 && (top + bottom).abs_diff(120) < 16,
            "{rotation}"
        );
    }
}

#[test]
fn turned_headings_read_upwards_or_downwards_as_asked() {
    for (rotation, x, y) in [(90, 0, 1), (-90, 0, -1), (45, -1, 1), (-45, -1, -1)] {
        let align = Alignment {
            rotation,
            v: VAlign::Center,
            h: HAlign::Center,
            ..Alignment::default()
        };
        let raster = cell_of(&written("M.....", align), 1, 0);
        let (left, top, right, bottom) = bounds(&raster);
        let weight = |of: fn(&(u32, u32)) -> u32| {
            let ink = dark(&raster);
            2.0 * f64::from(ink.iter().map(of).sum::<u32>()) / numbers::real(ink.len())
        };
        let to_the_right = weight(|p| p.0) - f64::from(left + right);
        let down = weight(|p| p.1) - f64::from(top + bottom);
        assert!(down * f64::from(y) > 5.0, "{rotation}");
        assert!(x == 0 || to_the_right * f64::from(x) > 5.0, "{rotation}");
    }
}

fn slanted(align: Alignment, merged: bool) -> BookView {
    view(|book| {
        let sheet = bare(book);
        sheet.default_col_width = 12.0;
        sheet.default_row_height = 75.0;
        for column in ["K", "M", "O", "Q", "S", "U", "W", "Y"] {
            text(sheet, &format!("{column}1"), "Quarterly result of the north");
            if merged {
                let beside = (column.as_bytes()[0] + 1) as char;
                sheet.merges.push(range(&format!("{column}1:{beside}2")));
            }
        }
        for column in ["K", "M", "O", "Q", "S", "U", "W", "Y"] {
            styled(book, &format!("{column}1"), aligned(align));
        }
    })
}

#[test]
fn slanted_headings_reach_over_filled_neighbours_in_every_tile() {
    for (rotation, v, merged) in [
        (45, VAlign::Bottom, false),
        (45, VAlign::Bottom, true),
        (30, VAlign::Top, false),
        (15, VAlign::Center, false),
        (15, VAlign::Center, true),
        (-30, VAlign::Bottom, false),
    ] {
        for h in [HAlign::Left, HAlign::Right] {
            let align = Alignment {
                rotation,
                v,
                h,
                ..Alignment::default()
            };
            let book = slanted(align, merged);
            assert_eq!(
                whole_equals_tiles(&book, 2.0),
                0,
                "{rotation} {v:?} {h:?} {merged}"
            );
        }
    }
    let align = Alignment {
        rotation: 45,
        ..Alignment::default()
    };
    let beyond = slanted(align, false).paint(0, 2.0, &Area::new(26.0 * 24.0, 0.0, 100.0, 150.0));
    assert!(dark(&beyond).len() > 100);
}

#[test]
fn stacked_letters_stand_below_each_other() {
    let align = Alignment {
        rotation: 255,
        ..Alignment::default()
    };
    let (left, top, right, bottom) = bounds(&cell_of(&written("abc", align), 1, 0));
    assert!(right - left < 20 && bottom - top > 80);
    assert!((left + right).abs_diff(120) < 8);
}

#[test]
fn a_long_word_goes_on_in_the_next_line() {
    let align = Alignment {
        wrap: true,
        v: VAlign::Top,
        ..Alignment::default()
    };
    let (_, _, right, bottom) = bounds(&cell_of(&written("Donaudampfschiff", align), 1, 0));
    assert!(bottom > 40);
    assert!(right < 118);
}

#[test]
fn indented_text_runs_over_too() {
    let align = Alignment {
        h: HAlign::Left,
        indent: 3,
        ..Alignment::default()
    };
    assert_ne!(dark(&cell_of(&written("indented", align), 2, 0)).len(), 0);
    assert_eq!(dark(&cell_of(&written("in", align), 2, 0)).len(), 0);
}

#[test]
fn text_is_centred_across_the_cells_that_ask_for_it() {
    let across = Alignment {
        h: HAlign::CenterAcross,
        ..Alignment::default()
    };
    let book = view(|book| {
        text(bare(book), "A1", "ab");
        for cell in ["A1", "B1", "C1"] {
            styled(book, cell, aligned(across));
        }
    });
    let found = [0, 1, 2, 3].map(|column| dark(&cell_of(&book, column, 0)).len());
    assert!(found[1] > 0);
    assert_eq!(found[0] + found[2] + found[3], 0);
    let (left, _, right, _) = bounds(&cell_of(&book, 1, 0));
    assert!((left + right).abs_diff(120) < 8);
}

#[test]
fn a_number_and_shrunk_text_have_the_room_of_all_cells_they_are_centred_across() {
    let across = |shrink: bool| Alignment {
        h: HAlign::CenterAcross,
        shrink,
        ..Alignment::default()
    };
    let drawn = |value: Value, cells: &[&str], align: Alignment| {
        let book = view(|book| {
            let sheet = bare(book);
            sheet.show_gridlines = true;
            sheet.set_value(at("A1"), value);
            for cell in cells {
                let style = Style {
                    num_fmt: NumFmt::new("mmmm yyyy"),
                    ..aligned(align)
                };
                styled(book, cell, style);
            }
        });
        book.paint(0, 2.0, &Area::new(0.0, 0.0, 360.0, 120.0))
    };
    let all = ["A1", "B1", "C1"];
    let date = |number: f64, cells: &[&str]| drawn(Value::Number(number), cells, across(false));
    let (september, november) = (46280.0, 46341.0);
    assert_eq!(date(september, &all[..1]), date(november, &all[..1]));
    assert_ne!(date(september, &all), date(november, &all));
    let words = |shrink: bool| drawn(Value::text("Quarter one 26"), &all, across(shrink));
    assert_eq!(words(true), words(false));
    let (left, _, right, _) = bounds(&words(true));
    assert!((left + right).abs_diff(360) < 8 && right - left > 120);
}

#[test]
fn stacked_signs_stay_with_their_letter() {
    let height = |words: &str| {
        let align = Alignment {
            rotation: 255,
            v: VAlign::Top,
            ..Alignment::default()
        };
        let (_, top, _, bottom) = bounds(&cell_of(&written(words, align), 1, 0));
        bottom - top
    };
    assert!(height("e\u{301}e\u{301}").abs_diff(height("éé")) < 6);
}

#[test]
fn text_asked_to_shrink_fits_its_cell() {
    let align = Alignment {
        shrink: true,
        ..Alignment::default()
    };
    let words = "nnnnnnnnnnnnnnnnnn|";
    let book = written(words, align);
    assert_eq!(dark(&cell_of(&book, 2, 0)).len(), 0);
    let (_, small_top, right, small_bottom) = bounds(&cell_of(&book, 1, 0));
    assert!((105..118).contains(&right));
    let (_, top, _, bottom) = bounds(&cell_of(&written("n|", align), 1, 0));
    assert!((small_bottom - small_top) * 3 < (bottom - top) * 2);
}

#[test]
fn text_asked_to_fill_repeats() {
    let fill = Alignment {
        h: HAlign::Fill,
        ..Alignment::default()
    };
    let (left, _, right, _) = bounds(&cell_of(&written("ab", fill), 1, 0));
    assert!(right - left > 80);
}

#[test]
fn text_from_right_to_left_starts_at_the_right() {
    let ends = |mirrored: bool| {
        let book = view(|book| {
            text(bare(book), "B1", "שלום");
            sheet(book).right_to_left = mirrored;
        });
        let (left, _, right, _) = bounds(&cell_of(&book, 1, 0));
        (left, right)
    };
    assert!(ends(false).1 > 105);
    assert!(ends(true).0 < 15);
}

#[test]
fn lowered_and_raised_letters_are_small_and_off_the_line() {
    let letter = |vert: VertAlign| {
        let book = view(|book| {
            text(bare(book), "B1", "x");
            let font = Letters {
                vert,
                ..Letters::default()
            };
            styled(
                book,
                "B1",
                Style {
                    font,
                    ..Style::default()
                },
            );
        });
        let (_, top, _, bottom) = bounds(&cell_of(&book, 1, 0));
        (top, bottom)
    };
    let (top, bottom) = letter(VertAlign::Baseline);
    let raised = letter(VertAlign::Superscript);
    let lowered = letter(VertAlign::Subscript);
    assert!(raised.1 - raised.0 < bottom - top && lowered.1 - lowered.0 < bottom - top);
    assert!(raised.1 + 3 < bottom && lowered.0 > raised.0 + 3);
}

fn with_strings(strings: &str) -> BookView {
    with_parts(strings, |sheet| sheet)
}

fn with_parts(strings: &str, change_sheet: impl Fn(String) -> String) -> BookView {
    let mut book = Workbook::new();
    let sheet = bare(&mut book);
    for (cell, words) in [("A1", "one"), ("A2", "two"), ("A3", "three")] {
        text(sheet, cell, words);
    }
    let formula = Cell {
        value: Value::Text("ab cd".into()),
        ..Cell::formula(Formula::new("A1&\"\""))
    };
    sheet.set_cell(at("A4"), formula);
    let table =
        format!("<sst xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">{strings}</sst>");
    reopened(&book, |name, part| match name {
        "xl/sharedStrings.xml" => table.clone(),
        "xl/worksheets/sheet1.xml" => change_sheet(part),
        _ => part,
    })
}

const MIXED: &str = r#"<si><r><t xml:space="preserve">ab </t></r><r><rPr><color rgb="FFFF0000"/><sz val="20"/><rFont val="Calibri"/></rPr><t>cd</t></r></si>"#;

#[test]
fn formatting_inside_a_cell_shows_where_it_was_typed() {
    let book = with_strings(&format!("{MIXED}<si><t>two</t></si><si><t>three</t></si>"));
    let red = [0, 1, 2, 3].map(|row| red_in(&cell_of(&book, 0, row)));
    assert!(red[0] > 20);
    assert_eq!(red[1..], [0, 0, 0]);
    let black = dark(&cell_of(&book, 0, 0));
    let first = cell_of(&book, 0, 0);
    let (left, right): (Vec<_>, Vec<_>) = black.into_iter().partition(|(x, _)| *x < 30);
    let reddish = |points: &[(u32, u32)]| points.iter().any(|(x, y)| first.pixel(*x, *y).unwrap()[0] > 200);
    assert!(!reddish(&left) && reddish(&right));
}

#[test]
fn strings_with_the_same_text_show_their_own_formatting() {
    let plain_first = MIXED.replace("<rPr><color rgb=\"FFFF0000\"/>", "<rPr><b/>");
    let book = with_strings(&format!("{plain_first}{MIXED}<si><t>three</t></si>"));
    let red = [0, 1].map(|row| red_in(&cell_of(&book, 0, row)));
    assert!(red[0] == 0 && red[1] > 20, "{red:?}");
}

#[test]
fn formatting_inside_a_string_kept_in_its_cell_shows() {
    let inline = MIXED.replace("si>", "is>");
    let plain = "<is><t>ab cd</t></is>";
    let strings = "<si><t>one</t></si><si><t>two</t></si><si><t>three</t></si>";
    let book = with_parts(strings, |sheet| {
        let cell = |sheet: String, cell: &str, string: &str| {
            let (before, rest) = sheet.split_at(sheet.find(&format!("<c r=\"{cell}\"")).unwrap());
            let (_, after) = rest.split_at(rest.find("</c>").unwrap());
            let typed = format!("<c r=\"{cell}\" t=\"inlineStr\">{string}");
            format!("{before}{typed}{after}")
        };
        cell(cell(sheet, "A1", &inline), "A2", plain)
    });
    let red = [0, 1].map(|row| red_in(&cell_of(&book, 0, row)));
    assert!(red[0] > 20 && red[1] == 0, "{red:?}");
}

#[test]
fn only_the_cell_whose_string_is_formatted_shows_it() {
    let mut book = with_strings(&format!("{MIXED}<si><t>ab cd</t></si><si><t>three</t></si>"));
    text(Arc::make_mut(&mut book.book).sheet_mut(0).unwrap(), "A3", "ab cd");
    let red = [0, 1, 2].map(|row| red_in(&cell_of(&book, 0, row)));
    assert!(red[0] > 20);
    assert_eq!(red[1..], [0, 0]);
}

#[test]
fn runs_that_do_not_fit_their_text_are_left_out() {
    let split = [0xC3_u8, 0xA4].map(|byte| format!("<r><rPr><b/></rPr><t>_x00{byte:02X}_</t></r>"));
    let odd = "<si><r><rPr><b/></rPr><t>_x0041</t></r><r><t>_x00e4_</t></r><r><t>_x00e4</t></r><r><t>_x0041_</t></r></si>";
    for strings in [odd.to_owned(), format!("<si>{}</si>", split.concat())] {
        let book = with_strings(&format!("{strings}<si><t>two</t></si><si><t>three</t></si>"));
        assert_ne!(dark(&cell_of(&book, 0, 0)).len(), 0);
    }
    let short = |bytes: usize| TextRun { bytes, font: None };
    let font = Letters::default();
    for runs in [
        vec![short(1), short(2)],
        vec![short(1)],
        vec![],
        vec![short(0), short(usize::MAX)],
    ] {
        let words = row::Words::mixed("ä€", false, &font, &runs, &Theme::default());
        assert!(words.all().width > 5.0);
    }
}

#[test]
fn a_formatted_string_shown_as_another_text_is_plain() {
    let mut book = with_strings(&format!("{MIXED}<si><t>two</t></si><si><t>three</t></si>"));
    let shown = Style {
        num_fmt: NumFmt::new(";;;\"aäbc\""),
        ..Style::default()
    };
    styled(Arc::make_mut(&mut book.book), "A1", shown);
    let raster = cell_of(&book, 0, 0);
    assert_ne!(dark(&raster).len(), 0);
    assert_eq!(red_in(&raster), 0);
}

#[test]
fn truth_and_errors_stand_in_the_middle() {
    for value in [Value::Bool(true), Value::Error(CellError::Div0)] {
        let book = view(|book| bare(book).set_value(at("B1"), value.clone()));
        let (left, _, right, _) = bounds(&cell_of(&book, 1, 0));
        assert!((left + right).abs_diff(120) < 8 && left > 10, "{value:?}");
    }
}

#[test]
fn only_text_that_may_wrap_takes_several_lines() {
    let height = |value: Value, wrap: bool| {
        let align = Alignment {
            wrap,
            ..Alignment::default()
        };
        let book = view(|book| {
            bare(book).set_value(at("B1"), value);
            styled(book, "B1", aligned(align));
        });
        let (_, top, _, bottom) = bounds(&cell_of(&book, 1, 0));
        bottom - top
    };
    let words = || Value::text("one\ntwo");
    assert!(height(words(), true) > 40 && height(words(), false) < 34);
    let shown = |words: &str| cell_of(&written(words, Alignment::default()), 1, 0);
    assert_eq!(shown("one\ntwo"), shown("one two"));
    assert!(height(Value::Number(1.234_567_89e-7), true) < 34);
}

#[test]
fn centred_text_keeps_a_margin_at_both_edges() {
    let words = "mmmmmmmmmmmmmmmm";
    let font = Font {
        family: "Calibri",
        size: 11.0 * row::PIXELS_PER_POINT,
        bold: false,
        italic: false,
    };
    let long = ink::Line::set(words, &font, 99).width;
    for part in [1.0, 0.98, 0.96] {
        let width = numbers::single((long * part + 5.0).round());
        let book = view(|book| {
            let sheet = bare(book);
            sheet.default_col_width = width;
            for (cell, words) in [("A1", "."), ("B1", words), ("C1", ".")] {
                text(sheet, cell, words);
            }
            let align = Alignment {
                h: HAlign::Center,
                ..Alignment::default()
            };
            styled(book, "B1", aligned(align));
        });
        let width = f64::from(width) * 2.0;
        let raster = book.paint(0, 2.0, &Area::new(width, 0.0, width, 120.0));
        let (left, _, right, _) = bounds(&raster);
        assert!(left >= 4 && right + 4 < raster.width, "{part} {left} {right}");
    }
}

#[test]
fn grid_lines_stop_where_text_runs_over_them() {
    let grey = |words: &str, align: HAlign| {
        let book = view(|book| {
            let sheet = bare(book);
            sheet.show_gridlines = true;
            text(sheet, "D1", words);
            let align = Alignment {
                h: align,
                v: VAlign::Top,
                ..Alignment::default()
            };
            styled(book, "D1", aligned(align));
            let filled = Style {
                fill: Fill::solid(Color::Rgb(0x0000_FF00)),
                ..Style::default()
            };
            styled(book, "E1", filled);
        });
        assert_eq!(whole_equals_tiles(&book, 2.37), 0);
        let raster = book.paint(0, 1.0, &Area::new(0.0, 0.0, 480.0, 120.0));
        assert_eq!(raster.pixel(250, 50), Some([0, 255, 0, 255]));
        assert_eq!(raster.pixel(299, 50), Some([0, 255, 0, 255]));
        assert_eq!(raster.pixel(100, 59), Some([0xD9, 0xD9, 0xD9, 255]));
        [59, 119, 179, 239, 299, 419].map(|x| raster.pixel(x, 50) != Some([255; 4]))
    };
    let long = "one two three four five six";
    assert_eq!(grey("one", HAlign::Left), [true; 6]);
    assert_eq!(grey(long, HAlign::Left), [true, true, true, false, true, true]);
    assert_eq!(grey(long, HAlign::Right), [true, false, false, true, true, true]);
}

#[test]
fn letters_out_of_sight_are_not_drawn() {
    let font = Font {
        family: "Calibri",
        size: 15.0,
        bold: false,
        italic: false,
    };
    let line = ink::Line::set(&"a".repeat(1000), &font, 1000);
    let mut ink = Ink::new(512, 512, Affine::IDENTITY);
    ink.line(&line, Affine::translate((0.0, 20.0)), opaque([0; 3]));
    assert!((60..90).contains(&ink.letters));
    let before = ink.letters;
    ink.clipped(&Rect::new(100.0, 0.0, 104.0, 30.0), |ink| {
        ink.line(&line, Affine::translate((0.0, 20.0)), opaque([0; 3]));
    });
    assert!((1..4).contains(&(ink.letters - before)));
}
