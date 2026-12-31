// SPDX-License-Identifier: LGPL-2.1-or-later
use super::select::whole_merges;
use super::sorting::lines_around;
use crate::region::{offered, typed_into};
use gridcraft_engine::cmd::formulas::function_list;
use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::display::cell_text;
use gridcraft_engine::model::python::is_py_formula;
use gridcraft_engine::model::{Visibility, Workbook};
use gridcraft_engine::{formula, functions as built_in, Clipboard, Session};
use serde_json::{json, Value as Json};
use std::sync::Arc;

const NO_CELL: &str = "no such cell";
const NO_SHEET: &str = "no such sheet";
const NO_TOOL: &str = "no such tool";
const NO_WIDTH: &str = "no such width";
pub const COPY: &str = "copy";
const CUT: &str = "cut";
const MOST_COPIED: u64 = 2_000_000;
const PASTE: &str = "paste";
const PASTE_OWN: &str = "pasteOwn";
const QUOTE: char = '"';
const BETWEEN_CELLS: [char; 3] = ['\t', '\n', '\r'];
const HIGHEST_ID_IN_EXCEL: u32 = 65_534;
const NO_PYTHON: &str = "no Python here";
const ROWS_BELOW: &str = "insertRowsBelow";
const COLUMN_WIDTH: &str = "columnWidth";
const FREEZE: &str = "freezePanes";
const UNFREEZE: &str = "unfreezePanes";
const SORT_UP: &str = "sortUp";
const SORT_DOWN: &str = "sortDown";

pub fn sheet_index(book: &Workbook, page: usize) -> Option<usize> {
    let sheets = book.sheets.iter().enumerate();
    let mut visible = sheets.filter(|(_, sheet)| sheet.visibility == Visibility::Visible);
    visible.nth(page).map(|(index, _)| index)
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
    let unchanged = book.sheet(sheet).is_some_and(|sheet| {
        let formula = sheet.cell(at).and_then(|cell| cell.formula.as_ref());
        let calculates_again = formula.is_some_and(|formula| formula.array.is_none());
        !calculates_again && offered(book, sheet, at) == input
    });
    if unchanged {
        return Ok(());
    }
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
    let given = given(session, page, area, tool, value)?;
    let mut with = option
        .zip(given)
        .map_or_else(|| json!({}), |(option, given)| json!({option: given}));
    if matches!(tool, SORT_UP | SORT_DOWN) {
        let lines = lines_around(book(session)?, page, area);
        if let Some((with, lines)) = with.as_object_mut().zip(lines) {
            with.insert("range".to_owned(), lines.a1().into());
        }
    }
    on_area(session, page, area, command, with).map(drop)
}

pub fn change_sheets(
    session: &mut Session,
    page: usize,
    tool: &str,
    value: &str,
    highest_id: &mut u32,
) -> Result<(), String> {
    let sheet = sheet_index(book(session)?, page).ok_or(NO_SHEET)?;
    let (command, with) = match tool {
        "add" => return add_sheet(session, sheet.saturating_add(1), highest_id),
        "rename" => ("sheet.rename", json!({"sheet": sheet, "name": value})),
        "delete" => ("home.deleteSheet", json!({"sheet": sheet})),
        _ => return Err(NO_TOOL.to_owned()),
    };
    let of_the_sheet = |copy: &Clipboard, book: &Workbook| copy.cut && copy.live_sheet(book) == Some(sheet);
    let loses_cut = tool == "delete"
        && session
            .clipboard
            .as_ref()
            .zip(book(session).ok())
            .is_some_and(|(copy, book)| of_the_sheet(copy, book));
    run(session, command, with)?;
    if loses_cut {
        session.clipboard = None;
    }
    Ok(())
}

fn add_sheet(session: &mut Session, place: usize, highest_id: &mut u32) -> Result<(), String> {
    run(session, "home.insertSheet", json!({"before": place}))?;
    let id = highest_id.saturating_add(1);
    if id <= HIGHEST_ID_IN_EXCEL {
        let document = session.doc_mut().map_err(|e| e.to_string())?;
        if let Some(sheet) = Arc::make_mut(&mut document.wb).sheet_mut(place) {
            sheet.file_id = id;
            *highest_id = id;
        }
    }
    Ok(())
}

pub fn highest_sheet_id(book: &Workbook) -> u32 {
    let kept = book.preserved.iter().flat_map(|kept| &kept.sheets);
    let kept = kept.map(|sheet| sheet.sheet_id);
    let own = book.sheets.iter().map(|sheet| sheet.file_id);
    own.chain(kept).max().unwrap_or_default()
}

pub fn sheet_name_problem(book: &Workbook, page: usize, name: &str) -> &'static str {
    let name = name.trim();
    let own = sheet_index(book, page);
    if name.is_empty() {
        "blank"
    } else if (0..book.sheets.len()).any(|other| Some(other) != own && is_named(book, other, name)) {
        "taken"
    } else if book.check_sheet_name(name, own).is_err() {
        "refused"
    } else {
        ""
    }
}

fn is_named(book: &Workbook, sheet: usize, name: &str) -> bool {
    book.sheet(sheet)
        .is_some_and(|sheet| sheet.name.to_lowercase() == name.to_lowercase())
}

fn given(
    session: &Session,
    page: usize,
    area: &str,
    tool: &str,
    value: &str,
) -> Result<Option<Json>, String> {
    Ok(Some(match tool {
        ROWS_BELOW => rows_below(book(session)?, page, area)?.into(),
        FREEZE => corner_to_freeze(value)?.into(),
        _ if value.is_empty() => return Ok(None),
        PASTE_OWN if session.clipboard.is_some() => return Ok(None),
        PASTE | PASTE_OWN => without_region(book(session)?, page, area, value)?.into(),
        COLUMN_WIDTH => value.parse::<f64>().ok().ok_or(NO_WIDTH)?.into(),
        _ => value.into(),
    }))
}

fn rows_below(book: &Workbook, page: usize, area: &str) -> Result<String, String> {
    let sheet = sheet_index(book, page).and_then(|index| book.sheet(index));
    let sheet = sheet.ok_or(NO_SHEET)?;
    let range = whole_merges(sheet, RangeRef::parse(area).ok_or(NO_CELL)?);
    let last = range.end.row.saturating_add(1);
    let (from, to) = (last.saturating_add(1), last.saturating_add(range.height()));
    Ok(format!("{from}:{to}"))
}

fn corner_to_freeze(cell: &str) -> Result<String, String> {
    let at = CellRef::parse(cell).filter(|at| at.row > 0 || at.col > 0);
    at.map(|at| at.a1()).ok_or_else(|| NO_CELL.to_owned())
}

fn without_region(book: &Workbook, page: usize, area: &str, text: &str) -> Result<String, String> {
    let sheet = sheet_index(book, page).ok_or(NO_SHEET)?;
    let corner = RangeRef::parse(area).ok_or(NO_CELL)?.start;
    let (mut down, mut right) = (0_i64, 0_i64);
    let mut made = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let (field, after) = rest.split_at(field_length(rest));
        match corner.offset(down, right) {
            Some(at) => made += &typed_into(field, book, sheet, at),
            _ => made += field,
        }
        let following = after
            .strip_prefix("\r\n")
            .or_else(|| after.strip_prefix(BETWEEN_CELLS))
            .unwrap_or_default();
        let mark = after.strip_suffix(following).unwrap_or(after);
        made += mark;
        rest = following;
        (down, right) = if mark == "\t" {
            (down, right.saturating_add(1))
        } else {
            (down.saturating_add(1), 0)
        };
    }
    Ok(made)
}

fn field_length(text: &str) -> usize {
    let from = quoted_length(text).unwrap_or_default();
    let rest = text.get(from..).unwrap_or_default();
    rest.find(BETWEEN_CELLS)
        .map_or(text.len(), |length| from.saturating_add(length))
}

fn quoted_length(text: &str) -> Option<usize> {
    let quotes = text.starts_with(QUOTE).then(|| text.match_indices(QUOTE))?;
    let mut places = quotes.map(|(at, _)| at).skip(1).peekable();
    while let Some(at) = places.next() {
        let after = at.saturating_add(1);
        if places.next_if_eq(&after).is_none() {
            return Some(after);
        }
    }
    None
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

pub fn copies(tool: &str) -> bool {
    matches!(tool, COPY | CUT)
}

pub fn copied(session: &Session) -> Option<String> {
    let copy = session.clipboard.as_ref()?;
    let sheet = copy.wb.sheet(copy.sheet)?;
    let (start, end) = (copy.range.start, copy.range.end);
    let area = if copy.range.count() > MOST_COPIED {
        let last = start.offset_clamped(1999, 999);
        RangeRef::new(start, CellRef::new(last.row.min(end.row), last.col.min(end.col)))
    } else {
        copy.range
    };
    let mut text = String::new();
    for row in (area.start.row..=area.end.row).filter(|row| !sheet.is_row_hidden(*row)) {
        for column in area.start.col..=area.end.col {
            if column > area.start.col {
                text.push('\t');
            }
            text += &as_field(cell_text(&copy.wb, sheet, CellRef::new(row, column)));
        }
        text.push('\n');
    }
    Some(text)
}

fn as_field(text: String) -> String {
    if text.contains(BETWEEN_CELLS) {
        format!("\"{}\"", text.replace(QUOTE, "\"\""))
    } else {
        text
    }
}

fn command(tool: &str) -> Option<(&'static str, Option<&'static str>)> {
    Some(match tool {
        COPY => ("edit.copy", None),
        CUT => ("edit.cut", None),
        PASTE | PASTE_OWN => ("edit.paste", Some("text")),
        "fillDown" => ("edit.fillDown", None),
        "fillRight" => ("edit.fillRight", None),
        "clear" => ("edit.clearContents", None),
        "colour" => ("home.fillColor", Some("color")),
        "number" => ("home.numberFormat", Some("code")),
        "border" => ("home.borders", Some("preset")),
        "bold" => ("home.bold", None),
        "insertRows" => ("home.insertRows", None),
        ROWS_BELOW => ("home.insertRows", Some("rows")),
        "insertColumns" => ("home.insertColumns", None),
        "deleteRows" => ("home.deleteRows", None),
        "deleteColumns" => ("home.deleteColumns", None),
        COLUMN_WIDTH => ("home.columnWidth", Some("chars")),
        FREEZE => ("view.freezePanes", Some("cell")),
        UNFREEZE => ("view.unfreezePanes", None),
        SORT_UP => ("data.sortAscending", Some("column")),
        SORT_DOWN => ("data.sortDescending", Some("column")),
        _ => return None,
    })
}

pub fn only_copies(tool: &str) -> bool {
    matches!(tool, COPY | CUT)
}

pub fn keeps_places(tool: &str) -> bool {
    matches!(
        tool,
        COPY | CUT
            | "fillDown"
            | "fillRight"
            | "clear"
            | "colour"
            | "number"
            | "border"
            | "bold"
            | COLUMN_WIDTH
            | FREEZE
            | UNFREEZE
    )
}

pub fn formula_problem(input: &str) -> Option<String> {
    let Some(typed) = input.strip_prefix('=') else {
        return signed_problem(input);
    };
    if is_py_formula(input) {
        return Some(NO_PYTHON.to_owned());
    }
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
                .or_else(|| wrong.map(|function| function.signature.to_owned()));
        }
    });
    problem
}

fn signed_problem(input: &str) -> Option<String> {
    let parses = |text: &str| formula::parse_closing_parens(text, formula::parse);
    let after_sign = input.strip_prefix(['+', '-'])?;
    let meant = after_sign.contains(['*', '/', '^', '(', '+', '-']);
    let mistake = parses(input).err().filter(|_| meant)?;
    let with_dot = input.replace(',', ".");
    let is_sum = parses(&with_dot).is_ok() && with_dot.parse::<f64>().is_err();
    is_sum.then(|| mistake.to_string())
}

#[must_use]
pub fn functions() -> Vec<(String, String)> {
    let text = |function: &Json, key: &str| function[key].as_str().map(str::to_owned);
    let list = function_list();
    let named = list
        .iter()
        .filter_map(|function| Some((text(function, "name")?, text(function, "signature")?)));
    named.collect()
}
