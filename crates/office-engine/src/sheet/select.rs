// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{BookView, Page};
use crate::view::Block;
use gridcraft_engine::core::{CellRef, RangeRef, Value, MAX_COLS, MAX_ROWS};
use gridcraft_engine::display;
use gridcraft_engine::model::Sheet;
use office_core::tiles::Area;

impl BookView {
    pub fn block(&self, page: usize, from: &str, to: &str) -> Option<Block> {
        let (page, sheet) = self.page(page)?;
        let (from, to) = (RangeRef::parse(from)?, RangeRef::parse(to)?);
        let range = whole_merges(sheet, from.union(&to));
        let shown = on_paper(page, range)?;
        let rect = page.axes.rect(shown);
        let single = whole_merges(sheet, RangeRef::cell(range.start)) == range;
        let name = if single { range.start.a1() } else { range.a1() };
        let style = self.book.styles.get(sheet.style_id(range.start));
        Some(Block {
            name,
            first: range.start.a1(),
            last: shown.end.a1(),
            cells: if single { 1 } else { range.count() },
            area: Area::new(rect.x0, rect.y0, rect.width(), rect.height()),
            number: style.num_fmt.as_str().to_owned(),
        })
    }

    pub fn sum(&self, page: usize, name: &str) -> Option<String> {
        let (_, sheet) = self.page(page)?;
        let range = RangeRef::parse(name)?;
        let used = range.intersection(&sheet.used_range()?)?;
        let numbers = sheet.cells.iter_range(used).filter_map(|(at, cell)| match cell.value {
            Value::Number(number) if !sheet.is_row_hidden(at.row) => Some((at, number)),
            _ => None,
        });
        let (mut first, mut sum, mut count) = (None, 0.0, 0);
        for (at, number) in numbers {
            first = first.or(Some(at));
            sum += number;
            count += 1;
        }
        let style = self.book.styles.get(sheet.style_id(first?));
        let format = style.num_fmt.as_str();
        let text = display::format(&Value::Number(sum), format, &self.book).text;
        (count > 1).then(|| text.to_string())
    }

    pub fn beside(&self, page: usize, cell: &str, down: i64, right: i64) -> Option<String> {
        let (page, sheet) = self.page(page)?;
        let from = whole_merges(sheet, RangeRef::cell(CellRef::parse(cell)?));
        let start = if down > 0 || right > 0 { from.end } else { from.start };
        let mut next = CellRef::new(
            if down > 0 { start.row } else { from.start.row },
            if right > 0 { start.col } else { from.start.col },
        );
        loop {
            next = next.offset(down, right)?;
            let hidden = page.axes.rect(RangeRef::cell(next)).area() <= 0.0;
            if !hidden {
                return Some(whole_merges(sheet, RangeRef::cell(next)).start.a1());
            }
        }
    }
}

fn whole_merges(sheet: &Sheet, mut range: RangeRef) -> RangeRef {
    loop {
        let grown = sheet
            .merges
            .iter()
            .filter(|merge| merge.intersects(&range))
            .fold(range, |range, merge| range.union(merge));
        if grown == range {
            return range;
        }
        range = grown;
    }
}

fn on_paper(page: &Page, range: RangeRef) -> Option<RangeRef> {
    let last = CellRef::new(page.axes.row_count - 1, page.axes.column_count - 1);
    range.intersection(&RangeRef::new(CellRef::new(0, 0), last))
}
