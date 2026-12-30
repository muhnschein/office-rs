// SPDX-License-Identifier: LGPL-2.1-or-later
use super::edit::sheet_index;
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::formula::{Expr, Reference, SheetSel};
use gridcraft_engine::model::{Sheet, Workbook};
use gridcraft_engine::selection::current_region;

const MOST_TITLES: usize = 5;
const MOST_TOTALS: usize = 6;
const SUMS: [&str; 9] = [
    "SUM",
    "SUBTOTAL",
    "AGGREGATE",
    "AVERAGE",
    "MEDIAN",
    "MIN",
    "MAX",
    "COUNT",
    "COUNTA",
];

pub fn lines_around(book: &Workbook, page: usize, area: &str) -> Option<RangeRef> {
    let sheet = sheet_index(book, page).and_then(|index| book.sheet(index))?;
    let held = RangeRef::parse(area).filter(RangeRef::is_single)?.start;
    if sheet.table_at(held).is_some() {
        return None;
    }
    let region = current_region(sheet, held);
    let rows = || region.start.row..=region.end.row;
    let is_title = |row: &u32| is_title(sheet, cells(region, *row));
    let adds_up = |row: &u32| cells(region, *row).any(|at| adds_up(sheet, at));
    let titles = rows().take(MOST_TITLES).take_while(is_title).last();
    let totals = rows().rev().take(MOST_TOTALS).filter(adds_up).last();
    if totals.is_some_and(|row| row < held.row) {
        return None;
    }
    let first = titles.map_or(region.start.row, |row| row.saturating_add(1));
    let last = totals.map_or(region.end.row, |row| row.saturating_sub(1));
    (first <= last).then(|| {
        let start = CellRef::new(first, region.start.col);
        RangeRef::new(start, CellRef::new(last, region.end.col))
    })
}

fn cells(region: RangeRef, row: u32) -> impl Iterator<Item = CellRef> {
    (region.start.col..=region.end.col).map(move |column| CellRef::new(row, column))
}

fn is_title(sheet: &Sheet, row: impl Iterator<Item = CellRef>) -> bool {
    let mut filled = row.filter(|at| !sheet.value(*at).is_empty());
    let (Some(only), None) = (filled.next(), filled.next()) else {
        return false;
    };
    let spans = |merge: &RangeRef| merge.contains(only) && merge.width() > 1;
    sheet.merges.iter().any(spans)
}

fn adds_up(sheet: &Sheet, at: CellRef) -> bool {
    let formula = sheet.cell(at).and_then(|cell| cell.formula.as_ref()?.expr());
    let Some(Expr::Call(name, given)) = formula else {
        return false;
    };
    let above = |part: &Expr| matches!(part, Expr::Ref(reference) if is_above(reference, sheet, at));
    SUMS.contains(&name.as_str()) && given.iter().any(above)
}

fn is_above(reference: &Reference, sheet: &Sheet, at: CellRef) -> bool {
    let here = match &reference.sheet {
        SheetSel::Current => true,
        SheetSel::Named(name) => name.eq_ignore_ascii_case(&sheet.name),
        SheetSel::Span(..) => false,
    };
    let range = reference.range();
    let columns = range.start.col..=range.end.col;
    here && range.height() > 1 && range.end.row < at.row && columns.contains(&at.col)
}
