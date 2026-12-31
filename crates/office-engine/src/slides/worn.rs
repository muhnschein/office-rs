// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::text::{Format, Look};
use serde_json::{json, Value};

#[derive(Clone)]
pub struct Worn {
    pub command: &'static str,
    pub params: Value,
    format: Format,
}

impl Worn {
    pub fn by_letters(format: &Format, look: &Look) -> Option<Self> {
        let (command, params) = match format {
            Format::Bold => ("format.bold", json!({"on": !look.bold})),
            Format::Italic => ("format.italic", json!({"on": !look.italic})),
            Format::Underline => ("format.underline", json!({"on": !look.underline})),
            Format::Color(color) if color.is_empty() => ("format.color", json!({"color": "tx1"})),
            Format::Color(color) => ("format.color", json!({"color": color})),
            Format::Size(size) => ("format.size", json!({"size": size})),
            Format::Font(font) => ("format.font", json!({"family": font})),
            Format::Highlight(color) if color.is_empty() => ("format.highlight", json!({})),
            Format::Highlight(color) => ("format.highlight", json!({"color": color})),
            _ => return None,
        };
        Some(Self {
            command,
            params,
            format: format.clone(),
        })
    }

    pub fn show_in(&self, look: &mut Look) {
        let on = self.params.get("on") == Some(&Value::Bool(true));
        match &self.format {
            Format::Bold => look.bold = on,
            Format::Italic => look.italic = on,
            Format::Underline => look.underline = on,
            Format::Color(color) if !color.is_empty() => look.color.clone_from(color),
            Format::Size(size) => look.size = *size,
            Format::Font(font) => look.font.clone_from(font),
            Format::Highlight(color) => look.highlight.clone_from(color),
            _ => {}
        }
    }
}
