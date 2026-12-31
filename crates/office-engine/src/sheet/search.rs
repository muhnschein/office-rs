// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{Axes, BookView};
use crate::search::{Hit, Search};
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::display::cell_text;
use gridcraft_engine::model::Sheet;
use office_core::tiles::Area;

impl BookView {
    pub(crate) fn search(&self, search: &mut Search) {
        for page in 0..self.pages.len() {
            let Some((kept, sheet)) = self.page(page) else {
                continue;
            };
            for at in self.cells_with(sheet, search) {
                stop::point();
                if search.is_over() {
                    return;
                }
                if let Some(area) = area_of(&kept.axes, &kept.merges, at) {
                    search.add(Hit {
                        page,
                        areas: vec![area],
                        in_note: None,
                    });
                }
            }
        }
    }

    fn cells_with(&self, sheet: &Sheet, search: &Search) -> Vec<CellRef> {
        if search.is_over() {
            return Vec::new();
        }
        let holds = |at: &CellRef| {
            stop::point();
            search.takes(&cell_text(&self.book, sheet, *at))
        };
        let written = sheet.cells.iter().filter(|(_, cell)| !cell.value.is_empty());
        let mut found: Vec<CellRef> = written.map(|(at, _)| at).filter(holds).collect();
        let written = found.len();
        found.extend(sheet.spill.keys().copied().filter(holds));
        if found.len() > written {
            found.sort_unstable_by_key(|at| (at.row, at.col));
            found.dedup();
        }
        found
    }
}

fn area_of(axes: &Axes, merges: &[RangeRef], at: CellRef) -> Option<Area> {
    let merge = merges.iter().find(|merge| merge.contains(at));
    let range = merge.copied().unwrap_or_else(|| RangeRef::new(at, at));
    let rect = axes.rect(range);
    let is_shown = range.start == at && rect.width() > 0.0 && rect.height() > 0.0;
    is_shown.then(|| Area::new(rect.x0, rect.y0, rect.width(), rect.height()))
}

#[cfg(test)]
mod tests;
