// SPDX-License-Identifier: LGPL-2.1-or-later
use gridcraft_engine::core::parse::canonical_typed_input;
use gridcraft_engine::core::Value;
use gridcraft_engine::model::{CalcMode, Visibility, Workbook};
use gridcraft_engine::{display, formula, functions, DocState, Session, Trust};
use serde_json::{json, Value as Json};
use std::sync::Arc;

const NO_SHEET: &str = "no such sheet";
const NO_TOOL: &str = "no such tool";

pub fn sheet_index(book: &Workbook, page: usize) -> Option<usize> {
    let visible = |index: &usize| book.sheets[*index].visibility == Visibility::Visible;
    (0..book.sheets.len()).filter(visible).nth(page)
}

fn book(session: &Session) -> Result<&Arc<Workbook>, String> {
    session.doc().map(|doc| &doc.wb).map_err(|e| e.to_string())
}

fn run(session: &mut Session, command: &str, with: Json) -> Result<Json, String> {
    session.execute(command, with).map_err(|e| e.to_string())
}

pub fn set_cell(session: &mut Session, page: usize, cell: &str, input: &str) -> Result<(), String> {
    let book = book(session)?;
    let sheet = sheet_index(book, page).ok_or(NO_SHEET)?;
    let plain = canonical_typed_input(input, book.date_system, book.region);
    let input = plain.as_deref().unwrap_or(input);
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
    let book = book(session)?;
    let sheet = sheet_index(book, page).ok_or(NO_SHEET)?;
    if tool == "paste" {
        book.set_active_sheet(sheet);
    }
    let (command, key, more) = command(tool).ok_or(NO_TOOL)?;
    let mut with = json!({"sheet": sheet, key: area});
    if let Some(more) = more {
        with[more] = value.into();
    }
    run(session, command, with).map(drop)
}

fn command(tool: &str) -> Option<(&'static str, &'static str, Option<&'static str>)> {
    Some(match tool {
        "copy" => ("edit.copy", "range", None),
        "cut" => ("edit.cut", "range", None),
        "paste" => ("edit.paste", "at", Some("text")),
        "fillDown" => ("edit.fillDown", "range", None),
        "fillRight" => ("edit.fillRight", "range", None),
        "clear" => ("edit.clearContents", "range", None),
        "colour" => ("home.fillColor", "range", Some("color")),
        "number" => ("home.numberFormat", "range", Some("code")),
        "border" => ("home.borders", "range", Some("preset")),
        "bold" => ("home.bold", "range", None),
        "insertRows" => ("home.insertRows", "rows", None),
        "insertColumns" => ("home.insertColumns", "cols", None),
        "deleteRows" => ("home.deleteRows", "rows", None),
        "deleteColumns" => ("home.deleteColumns", "cols", None),
        "sortUp" => ("data.sortAscending", "range", Some("column")),
        "sortDown" => ("data.sortDescending", "range", Some("column")),
        _ => return None,
    })
}

pub fn keeps_places(tool: &str) -> bool {
    matches!(
        tool,
        "copy" | "fillDown" | "fillRight" | "clear" | "colour" | "number" | "border" | "bold"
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
            let wrong = functions::lookup(name).filter(|function| !function.accepts(given.len()));
            problem = problem.take().or(wrong.map(|function| function.signature.to_owned()));
        }
    });
    problem
}

pub struct Scratch {
    session: Session,
}

impl Scratch {
    pub fn new() -> Scratch {
        let mut session = Session::new();
        let empty = DocState::from_saved(Workbook::new(), None, String::new(), Trust::FromFile);
        session.add_document(empty);
        Scratch { session }
    }

    pub fn load(&mut self, book: &Workbook) {
        let mut copy = book.clone();
        copy.calc.mode = CalcMode::Manual;
        self.session.set_region_override(copy.region);
        if let Ok(doc) = self.session.doc_mut() {
            doc.wb = Arc::new(copy);
            doc.undo.clear();
            doc.redo.clear();
        }
    }

    pub fn book(&self) -> Option<&Arc<Workbook>> {
        book(&self.session).ok()
    }

    pub fn session(&mut self) -> &mut Session {
        &mut self.session
    }

    pub fn result(&mut self, page: usize, cell: &str, input: &str) -> Option<String> {
        let book = Arc::clone(self.book()?);
        let sheet = sheet_index(&book, page)?;
        book.set_active_sheet(sheet);
        let with = json!({"formula": input, "cell": cell});
        let found = run(&mut self.session, "formulas.evaluate", with).ok()?;
        let at = gridcraft_engine::core::CellRef::parse(cell)?;
        let style = book.styles.get(book.sheet(sheet)?.style_id(at));
        Some(shown(&found, style.num_fmt.as_str(), &book))
    }

    pub fn copied(&mut self, page: usize, area: &str) -> Option<String> {
        let sheet = sheet_index(self.book()?, page)?;
        let with = json!({"sheet": sheet, "range": area});
        let copied = run(&mut self.session, "edit.copy", with).ok()?;
        copied["text"].as_str().map(str::to_owned)
    }
}

fn shown(found: &Json, format: &str, book: &Workbook) -> String {
    let value = match found {
        Json::Null => Value::Number(0.0),
        Json::Bool(truth) => Value::Bool(*truth),
        Json::Number(number) => Value::Number(number.as_f64().unwrap_or_default()),
        Json::String(text) => Value::text(text.as_str()),
        other => return other["error"].as_str().unwrap_or("…").to_owned(),
    };
    display::format(&value, format, book).text.to_string()
}
