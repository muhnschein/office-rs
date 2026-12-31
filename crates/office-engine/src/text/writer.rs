// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::session::Refusal;
use crate::text::shift::place_now;
use crate::text::step::{Align, Format, Row, Spot, TextStep};
use crate::text::word_around;
use office_core::typing::Edit;
use serde_json::{json, Value};
use std::mem::take;
use wordcraft_engine::doc::para::OBJ;
use wordcraft_engine::doc::props::Highlight;
use wordcraft_engine::doc::Pos;
use wordcraft_engine::{Selection, Session};

#[derive(Clone, Default)]
enum Hold {
    #[default]
    Nothing,
    Caret,
    Word(Pos, Pos),
    OtherEnd(Pos),
}

#[derive(Default)]
pub struct Writer {
    composed: usize,
    hold: Hold,
    copied: Option<String>,
}

impl Writer {
    pub fn composed(&self) -> usize {
        self.composed
    }

    pub fn rest(&mut self) {
        self.composed = 0;
        self.hold = Hold::Nothing;
    }

    pub fn step(&mut self, session: &mut Session, step: &TextStep) -> Result<(), Refusal> {
        let composed = take(&mut self.composed);
        let hold = take(&mut self.hold);
        match step {
            TextStep::Edit(edit) => return self.edit(session, edit, composed),
            TextStep::Caret(spot) => {
                if let Some(at) = place_now(spot, &session.doc) {
                    select(session, at.clone(), at);
                }
            }
            TextStep::Word(spot) => self.hold = hold_word(session, spot),
            TextStep::Grab { end } => self.hold = grab(session, *end),
            TextStep::Stretch(spot) | TextStep::Drag(spot) => {
                drag(session, &hold, spot);
                self.hold = hold;
            }
            TextStep::Drop => {}
            TextStep::Paste(text) if self.copied.as_ref() == Some(text) => {
                return run(session, "edit.paste", &json!({}));
            }
            TextStep::Paste(text) if text.is_empty() => {}
            TextStep::Paste(text) => return run(session, "edit.pasteText", &json!({"text": text})),
            TextStep::Copy(_) | TextStep::Cut(_) if session.sel.is_collapsed() => {}
            TextStep::Copy(text) => return self.take(session, "edit.copy", text),
            TextStep::Cut(text) => return self.take(session, "edit.cut", text),
            TextStep::Format(format) => return apply(session, format),
        }
        Ok(())
    }

    fn take(&mut self, session: &mut Session, command: &str, text: &str) -> Result<(), Refusal> {
        run(session, command, &json!({}))?;
        self.copied = Some(text.to_owned());
        run(session, "edit.clearClipboard", &json!({}))
    }

    fn edit(&mut self, session: &mut Session, edit: &Edit, before: usize) -> Result<(), Refusal> {
        match edit {
            Edit::Replace {
                back,
                ahead,
                text,
                composed,
            } => {
                replace(session, (*back, *ahead), text, before > 0 || *composed > 0)?;
                self.composed = *composed;
                Ok(())
            }
            Edit::Backspace => run(session, "text.backspace", &json!({})),
            Edit::Enter => run(session, "text.newParagraph", &json!({})),
            Edit::Place(chars) => {
                let mut at = session.sel.focus.clone();
                at.off = 0;
                at.off = ahead_by(session, &at, *chars);
                session.set_selection(Selection::caret(at));
                self.composed = before;
                Ok(())
            }
        }
    }
}

fn run(session: &mut Session, command: &str, params: &Value) -> Result<(), Refusal> {
    session.run_ime(command, params).map_err(Refusal::from_engine)?;
    Ok(())
}

fn select(session: &mut Session, anchor: Pos, focus: Pos) {
    let new = Selection { anchor, focus };
    if new != session.sel {
        session.close_typing();
        session.pending = None;
        session.set_selection(new);
    }
}

pub fn back_by(session: &Session, at: &Pos, chars: usize) -> usize {
    let paragraph = session.doc.para_at(at);
    let before = paragraph.and_then(|p| p.text.get(..at.off)).unwrap_or_default();
    let passed = before.char_indices().rev().take(chars).last();
    passed.map_or(at.off, |(start, _)| start)
}

fn ahead_by(session: &Session, at: &Pos, chars: usize) -> usize {
    let paragraph = session.doc.para_at(at);
    let after = paragraph.and_then(|p| p.text.get(at.off..)).unwrap_or_default();
    let passed = after.chars().take(chars).map(char::len_utf8).sum();
    at.off.saturating_add(passed)
}

fn follows_object(session: &Session, at: &Pos) -> bool {
    let before = session.doc.para_at(at).and_then(|p| p.text.get(..at.off));
    before.is_some_and(|before| before.ends_with(OBJ))
}

fn replace(
    session: &mut Session,
    (back, ahead): (usize, usize),
    text: &str,
    composing: bool,
) -> Result<(), Refusal> {
    let (mut start, mut end) = session.sel.ordered();
    start.off = back_by(session, &start, back);
    end.off = ahead_by(session, &end, ahead);
    if start == end && text.is_empty() {
        return Ok(());
    }
    if (back, ahead, text) == (1, 0, "") && follows_object(session, &end) {
        return run(session, "text.backspace", &json!({}));
    }
    if (back, ahead) == (0, 0) {
        return write_over(session, text);
    }
    let joins = session.typing_open() && (composing || !text.is_empty());
    let range = Selection {
        anchor: start,
        focus: end,
    };
    replace_range(session, range, text, joins)
}

fn write_over(session: &mut Session, text: &str) -> Result<(), Refusal> {
    if text.is_empty() {
        run(session, "text.delete", &json!({}))
    } else {
        run(session, "text.insert", &json!({"text": text}))
    }
}

fn replace_range(session: &mut Session, range: Selection, text: &str, joins: bool) -> Result<(), Refusal> {
    let own = session.sel.clone();
    let mark = session.undo_mark();
    if !joins {
        session.checkpoint(if text.is_empty() { "Delete" } else { "Typing" });
    }
    session.set_selection(range);
    if text.is_empty() {
        session.join_next_undo();
    }
    let outcome = write_over(session, text);
    if outcome.is_err() {
        session.revert_since(mark);
        session.set_selection(own);
    }
    if joins {
        session.continue_typing();
    }
    outcome
}

fn hold_word(session: &mut Session, spot: &Spot) -> Hold {
    let word = place_now(spot, &session.doc).and_then(|at| word_around(&session.doc, &at));
    let Some((start, end)) = word else {
        return Hold::Nothing;
    };
    select(session, start.clone(), end.clone());
    Hold::Word(start, end)
}

fn grab(session: &mut Session, end: bool) -> Hold {
    let (start, stop) = session.sel.ordered();
    if start == stop {
        return Hold::Caret;
    }
    let (fixed, held) = if end { (start, stop) } else { (stop, start) };
    session.set_selection(Selection {
        anchor: fixed.clone(),
        focus: held,
    });
    Hold::OtherEnd(fixed)
}

fn drag(session: &mut Session, hold: &Hold, spot: &Spot) {
    let Some(at) = place_now(spot, &session.doc) else {
        return;
    };
    match hold {
        Hold::Caret => select(session, at.clone(), at),
        Hold::OtherEnd(fixed) if at.story == fixed.story && at != *fixed => {
            select(session, fixed.clone(), at);
        }
        Hold::Word(start, end) if at.story == start.story => {
            let (anchor, focus) = if at < *start {
                (end.clone(), at)
            } else {
                (start.clone(), at.max(end.clone()))
            };
            select(session, anchor, focus);
        }
        Hold::Nothing | Hold::OtherEnd(_) | Hold::Word(..) => {}
    }
}

fn highlight_name(color: &str) -> &'static str {
    let is_shown = |known: &&Highlight| {
        known
            .rgb()
            .is_some_and(|rgb| super::passage::web_color(&rgb.hex()) == color)
    };
    let known = Highlight::ALL.iter().find(is_shown);
    known.unwrap_or(&Highlight::None).ooxml()
}

fn apply(session: &mut Session, format: &Format) -> Result<(), Refusal> {
    let look = super::passage::look(session);
    let (command, params) = match format {
        Format::Bold => ("format.bold", json!({"value": !look.bold})),
        Format::Italic => ("format.italic", json!({"value": !look.italic})),
        Format::Underline => ("format.underline", json!({"value": !look.underline})),
        Format::Bullets => ("para.bullets", json!({"off": look.bullets})),
        Format::Color(color) if color.is_empty() => ("format.color", json!({"color": "auto"})),
        Format::Color(color) => ("format.color", json!({"color": color})),
        Format::Style(style) => return apply_style(session, style),
        Format::Size(size) => ("format.size", json!({"size": size})),
        Format::Font(font) => ("format.font", json!({"name": font})),
        Format::Align(align) => ("para.align", json!({"value": align_name(*align)})),
        Format::Highlight(color) => ("format.highlight", json!({"color": highlight_name(color)})),
        Format::Clear => ("format.clear", json!({})),
        Format::Row(Row::Above) => ("table.insertRowAbove", json!({})),
        Format::Row(Row::Below) => ("table.insertRowBelow", json!({})),
        Format::Row(Row::Delete) => ("table.deleteRow", json!({})),
    };
    run(session, command, &params)
}

fn apply_style(session: &mut Session, style: &str) -> Result<(), Refusal> {
    let own = session.sel.clone();
    let (start, end) = own.ordered();
    let steps = session.undo_mark();
    if start.story == end.story && start.path == end.path {
        session.set_selection(Selection::caret(start));
    }
    let outcome = run(session, "para.style", &json!({"style": style}));
    if session.undo_mark() != steps {
        session.undo();
        session.set_selection(own.clone());
        session.redo();
    }
    session.set_selection(own);
    outcome
}

fn align_name(align: Align) -> &'static str {
    match align {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Justify => "justify",
    }
}
