// SPDX-License-Identifier: LGPL-2.1-or-later
use gridcraft_engine::cmd::format::approx_text_width;
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::display::cell_text;
use gridcraft_engine::model::Workbook;
use std::collections::BTreeMap;
use std::sync::Arc;

const WIDEST: f32 = 240.0;
const MARGIN: f32 = 6.0;
const ROWS: u32 = 1000;
const COLUMNS: u32 = 256;

pub fn widen_to_fit(book: &mut Arc<Workbook>) {
    let widths: Vec<BTreeMap<u32, f32>> = book.sheets.iter().map(|sheet| fitting(book, sheet)).collect();
    for (sheet, widths) in Arc::make_mut(book).sheets.iter_mut().zip(widths) {
        let sheet = Arc::make_mut(sheet);
        for (column, width) in widths {
            if width > sheet.default_col_width {
                sheet
                    .cols
                    .entry(column)
                    .or_default()
                    .set_size(Some(width.min(WIDEST)));
            }
        }
    }
}

fn fitting(book: &Workbook, sheet: &gridcraft_engine::model::Sheet) -> BTreeMap<u32, f32> {
    let mut widths = BTreeMap::new();
    let first = RangeRef::new(CellRef::new(0, 0), CellRef::new(ROWS - 1, COLUMNS - 1));
    for (at, _) in sheet.cells.iter_range(first) {
        stop::point();
        let font = &book.styles.get(sheet.style_id(at)).font;
        let text = cell_text(book, sheet, at);
        let widest = text
            .lines()
            .map(|line| approx_text_width(line, font.size, font.bold) + MARGIN)
            .fold(0.0, f32::max);
        let width: &mut f32 = widths.entry(at.col).or_default();
        *width = width.max(widest);
    }
    widths
}
