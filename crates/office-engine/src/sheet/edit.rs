// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::region::{typed, typed_into};
use gridcraft_engine::cmd::formulas::function_list;
use gridcraft_engine::core::CellRef;
use gridcraft_engine::model::{Visibility, Workbook};
use gridcraft_engine::{formula, functions as built_in, Session};
use serde_json::{json, Value as Json};
use std::sync::Arc;

const NO_CELL: &str = "no such cell";
const NO_SHEET: &str = "no such sheet";
const NO_TOOL: &str = "no such tool";
const PASTE: &str = "paste";

pub fn sheet_index(book: &Workbook, page: usize) -> Option<usize> {
    let visible = |index: &usize| book.sheets[*index].visibility == Visibility::Visible;
    (0..book.sheets.len()).filter(visible).nth(page)
}

pub fn book(session: &Session) -> Result<&Arc<Workbook>, String> {
    session.doc().map(|doc| &doc.wb).map_err(|e| e.to_string())
}

fn run(session: &mut Session, command: &str, with: Json) -> Result<Json, String> {
    session.execute(command, with).map_err(|e| e.to_string())
}

pub fn set_cell(session: &mut Session, page: usize, cell: &str, input: &str) -> Result<(), String> {
    let book = book(session)?;
    let sheet = sheet_index(book, page).ok_or(NO_SHEET)?;
    let at = CellRef::parse(cell).ok_or(NO_CELL)?;
    let input = typed_into(input, book, sheet, at);
    let with = json!({"sheet": sheet, "cell": cell, "input": input});
    run(session, "cell.set", with).map(drop)
}

pub fn use_tool(
    session: &mut Session,
    page: usize,
    area: &str,
    tool: &str,
    value: &str,
) -> Result<(), String> {
    let (command, option) = command(tool).ok_or(NO_TOOL)?;
    let given = option.filter(|_| !value.is_empty());
    let plain = (tool == PASTE).then(|| without_region(session, value));
    let value = plain.as_deref().unwrap_or(value);
    let with = given.map_or_else(|| json!({}), |option| json!({option: value}));
    on_area(session, page, area, command, with).map(drop)
}

fn without_region(session: &Session, text: &str) -> String {
    let own = session.clipboard.as_ref().is_some_and(|own| own.text == text);
    match book(session) {
        Ok(book) if !own => text
            .split_inclusive(['\t', '\n', '\r'])
            .map(|field| {
                let cell = field.trim_end_matches(['\t', '\n', '\r']);
                typed(cell, book) + &field[cell.len()..]
            })
            .collect(),
        _ => text.to_owned(),
    }
}

pub fn on_area(
    session: &mut Session,
    page: usize,
    area: &str,
    command: &str,
    with: Json,
) -> Result<Json, String> {
    let before = Arc::clone(book(session)?);
    let sheet = sheet_index(&before, page).ok_or(NO_SHEET)?;
    let shown = before.active_sheet.clone();
    let selected = run(session, "selection.set", json!({"sheet": sheet, "range": area}));
    let done = selected.and_then(|_| run(session, command, with));
    for book in [&before, book(session)?] {
        book.active_sheet.set(shown.get());
        book.active_sheet.set_imported_chart(shown.imported_chart());
    }
    done
}

fn command(tool: &str) -> Option<(&'static str, Option<&'static str>)> {
    Some(match tool {
        "copy" => ("edit.copy", None),
        "cut" => ("edit.cut", None),
        PASTE => ("edit.paste", Some("text")),
        "fillDown" => ("edit.fillDown", None),
        "fillRight" => ("edit.fillRight", None),
        "clear" => ("edit.clearContents", None),
        "colour" => ("home.fillColor", Some("color")),
        "number" => ("home.numberFormat", Some("code")),
        "border" => ("home.borders", Some("preset")),
        "bold" => ("home.bold", None),
        "insertRows" => ("home.insertRows", None),
        "insertColumns" => ("home.insertColumns", None),
        "deleteRows" => ("home.deleteRows", None),
        "deleteColumns" => ("home.deleteColumns", None),
        "sortUp" => ("data.sortAscending", Some("column")),
        "sortDown" => ("data.sortDescending", Some("column")),
        _ => return None,
    })
}

pub fn keeps_places(tool: &str) -> bool {
    matches!(
        tool,
        "copy" | "cut" | "fillDown" | "fillRight" | "clear" | "colour" | "number" | "border" | "bold"
    )
}

pub fn formula_problem(input: &str) -> Option<String> {
    let typed = input.strip_prefix('=')?;
    let parsed = match formula::parse_closing_parens(typed, formula::parse) {
        Ok(parsed) => parsed,
        Err(error) => return Some(error.to_string()),
    };
    let mut problem = None;
    parsed.walk(&mut |part| {
        if let formula::Expr::Call(name, given) = part {
            let wrong = built_in::lookup(name).filter(|function| !function.accepts(given.len()));
            problem = problem
                .take()
                .or(wrong.map(|function| function.signature.to_owned()));
        }
    });
    problem
}

pub fn functions() -> Vec<(String, String)> {
    let text = |function: &Json, key: &str| function[key].as_str().map(str::to_owned);
    let list = function_list();
    let named = list
        .iter()
        .filter_map(|function| Some((text(function, "name")?, text(function, "signature")?)));
    named.collect()
}
