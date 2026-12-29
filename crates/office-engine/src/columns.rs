// SPDX-License-Identifier: LGPL-2.1-or-later
use gridcraft_engine::{Result, Session};
use serde_json::json;
use std::sync::Arc;

const WIDEST: f32 = 240.0;

pub fn widen_to_fit(session: &mut Session) -> Result<()> {
    for sheet in 0..session.doc()?.wb.sheets.len() {
        session.execute(
            "home.autofitColumnWidth",
            json!({"sheet": sheet, "cols": "A:XFD"}),
        )?;
    }
    let document = session.doc_mut()?;
    for sheet in &mut Arc::make_mut(&mut document.wb).sheets {
        let narrowest = sheet.default_col_width;
        for column in Arc::make_mut(sheet).cols.values_mut() {
            let fitting = column.size.map(|size| size.min(WIDEST).max(narrowest));
            column.set_size(fitting);
        }
    }
    document.undo.clear();
    document.saved = Arc::clone(&document.wb);
    Ok(())
}
