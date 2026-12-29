// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{BookView, Page, LEAST_SIZE};
use crate::region::keeps_text;
use crate::view::Block;
use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::display;
use gridcraft_engine::model::{points_to_chars, EditRange, LineIndex, Sheet, Workbook};
use office_core::tiles::Area;
use std::sync::Arc;

const MOST_MERGE_CHECKS: usize = 4_000_000;

impl BookView {
    pub fn workbook(&self) -> &Arc<Workbook> {
        &self.book
    }

    pub fn block(&self, page: usize, from: &str, to: &str) -> Option<Block> {
        let (page, sheet) = self.page(page)?;
        let (from, to) = (RangeRef::parse(from)?, RangeRef::parse(to)?);
        let range = whole_merges(sheet, from.union(&to));
        let shown = on_paper(page, range)?;
        let rect = page.axes.rect(shown);
        let single = range.is_single() || sheet.merges.contains(&range);
        let style = self.book.styles.get(sheet.style_id(range.start));
        Some(Block {
            name: if single { range.start.a1() } else { range.a1() },
            first: range.start.a1(),
            last: shown.end.a1(),
            cells: if single { 1 } else { range.count() },
            area: Area::new(rect.x0, rect.y0, rect.width(), rect.height()),
            number: style.num_fmt.as_str().to_owned(),
            bold: style.font.bold,
            rows: range.height(),
            column_width: points_to_chars(f64::from(sheet.col_width(range.start.col))),
        })
    }

    pub fn sum(&self, page: usize, name: &str) -> Option<String> {
        let (_, sheet) = self.page(page)?;
        let (mut first, mut sum, mut count) = (None, 0.0, 0_u64);
        for (at, number) in numbers(sheet, RangeRef::parse(name)?) {
            first = first.or(Some(at));
            sum += number;
            count += 1;
        }
        if count < 2 {
            return None;
        }
        let style = self.book.styles.get(sheet.style_id(first?));
        let format = style.num_fmt.as_str();
        Some(display::format(&Value::Number(sum), format, &self.book).text)
    }

    pub fn beside(&self, page: usize, cell: &str, down: i64, right: i64) -> Option<String> {
        let (page, sheet) = self.page(page)?;
        let from = whole_merges(sheet, RangeRef::cell(CellRef::parse(cell)?));
        let row = next_line(&page.axes.rows, from.start.row, from.end.row, down)?;
        let column = next_line(&page.axes.columns, from.start.col, from.end.col, right)?;
        let next = on_paper(page, RangeRef::cell(CellRef::new(row, column)))?;
        Some(whole_merges(sheet, next).start.a1())
    }

    pub fn locked(&self, page: usize, cell: &str) -> bool {
        let Some(((_, sheet), at)) = self.page(page).zip(CellRef::parse(cell)) else {
            return false;
        };
        let open = |range: &EditRange| {
            range.password.is_none() && range.security_descriptor.is_none() && range.contains(at)
        };
        let protected = sheet.is_protected()
            && self.book.styles.get(sheet.style_id(at)).protection.locked
            && !sheet.edit_ranges.iter().any(open);
        protected || inside_array(sheet, at)
    }

    pub fn keeps_text(&self, page: usize, cell: &str) -> bool {
        let found = self.page(page).zip(CellRef::parse(cell));
        found.is_some_and(|((_, sheet), at)| keeps_text(&self.book, sheet, at))
    }

    pub fn decimal(&self) -> char {
        self.book.region.decimal
    }
}

fn inside_array(sheet: &Sheet, at: CellRef) -> bool {
    let fixed = |anchor: &CellRef| {
        let formula = sheet.cell(*anchor).and_then(|cell| cell.formula.as_ref());
        formula.and_then(|formula| formula.array)
    };
    sheet
        .spill_ranges
        .keys()
        .filter(|anchor| **anchor != at)
        .filter_map(fixed)
        .any(|array| array.contains(at))
}

fn numbers(sheet: &Sheet, range: RangeRef) -> impl Iterator<Item = (CellRef, f64)> + '_ {
    let stored = sheet.cells.iter_range(range).map(|(at, cell)| (at, &cell.value));
    let spilled = sheet
        .spill
        .range(range.start..=range.end)
        .filter(move |(at, _)| range.contains(**at) && !sheet.cells.has(**at))
        .map(|(at, value)| (*at, value));
    let mut row = (range.start.row, sheet.is_row_hidden(range.start.row));
    stored.chain(spilled).filter_map(move |(at, value)| {
        if at.row != row.0 {
            row = (at.row, sheet.is_row_hidden(at.row));
        }
        match value {
            Value::Number(number) if !row.1 => Some((at, *number)),
            _ => None,
        }
    })
}

fn next_line(lines: &LineIndex, first: u32, last: u32, step: i64) -> Option<u32> {
    match step.signum() {
        0 => Some(first),
        1 => lines.next_visible(last + 1),
        _ => {
            let edge = lines.start(first);
            (edge > 0.0).then(|| lines.at(edge - f64::from(LEAST_SIZE) / 2.0))
        }
    }
}

pub fn whole_merges(sheet: &Sheet, mut range: RangeRef) -> RangeRef {
    if range.is_full_cols() || range.is_full_rows() {
        return range;
    }
    let passes = MOST_MERGE_CHECKS / sheet.merges.len().max(1);
    for _ in 0..passes.max(1) {
        let grow = |range: RangeRef, merge: &RangeRef| {
            if merge.intersects(&range) {
                range.union(merge)
            } else {
                range
            }
        };
        let grown = sheet.merges.iter().fold(range, grow);
        if grown == range {
            break;
        }
        range = grown;
    }
    range
}

fn on_paper(page: &Page, range: RangeRef) -> Option<RangeRef> {
    let last = CellRef::new(page.axes.row_count - 1, page.axes.column_count - 1);
    range.intersection(&RangeRef::new(CellRef::new(0, 0), last))
}
