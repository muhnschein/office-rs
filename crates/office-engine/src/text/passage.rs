// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::text::step::{Align, Look, TextSpot, Writing};
use crate::text::writer::back_by;
use crate::text::TextView;
use office_core::numbers::single;
use office_core::tiles::Area;
use office_core::typing::Paragraph;
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use wordcraft_engine::cmd::format::cached_state;
use wordcraft_engine::doc::props::{Align as Aligned, CharProps, ParaProps};
use wordcraft_engine::doc::section::NumFormat;
use wordcraft_engine::doc::styles::{Style, StyleSheet};
use wordcraft_engine::doc::Pos;
use wordcraft_engine::Session;

const PARAGRAPHS_LOOKED_AT: usize = 500;

pub struct Passage {
    writing: Writing,
    caret: Pos,
    start: Pos,
    end: Pos,
    marks: OnceLock<Vec<Area>>,
}

impl Passage {
    pub fn new(session: &Session, text: &TextView, composed: usize) -> Self {
        let (start, end) = session.sel.ordered();
        let caret = session.sel.focus.clone();
        let composed_from = Pos {
            off: back_by(session, &caret, composed),
            ..caret.clone()
        };
        let writing = Writing {
            paragraph: paragraph(session),
            caret: text.bar(&caret),
            start: text.bar(&start),
            end: text.bar(&end),
            selecting: start != end,
            composed: if composed_from == caret {
                Vec::new()
            } else {
                text.areas(0, &composed_from, &caret)
            },
            look: look(session),
        };
        Self {
            writing,
            caret,
            start,
            end,
            marks: OnceLock::new(),
        }
    }

    pub fn writing(&self) -> &Writing {
        &self.writing
    }

    pub fn spot(&self, text: &TextView, page: usize, at: (f64, f64)) -> Option<TextSpot> {
        Some(self.spot_at(text, text.hit(page, at)?))
    }

    pub fn reach(&self, text: &TextView, page: usize, at: (f64, f64)) -> Option<TextSpot> {
        if !self.writing.selecting {
            return self.spot(text, page, at);
        }
        Some(self.spot_at(text, text.hit_in(page, self.caret.story, at)?))
    }

    fn spot_at(&self, text: &TextView, at: Pos) -> TextSpot {
        TextSpot {
            at,
            caret: self.caret.clone(),
            seen: Arc::clone(&text.document),
        }
    }

    pub fn marks(&self, text: &TextView, from: f64, to: f64) -> Vec<Area> {
        if !self.writing.selecting {
            return Vec::new();
        }
        let all = self.marks.get_or_init(|| text.areas(0, &self.start, &self.end));
        let near = all.iter().filter(|area| area.bottom() >= from && area.y <= to);
        near.copied().collect()
    }

    pub fn selected_text(&self, text: &TextView) -> String {
        text.text_between(&self.start, &self.end)
    }
}

fn paragraph(session: &Session) -> Paragraph {
    let (start, end) = session.sel.ordered();
    let text = session
        .doc
        .para_at(&start)
        .map_or("", |paragraph| &paragraph.text);
    let chars = |off: usize| text.get(..off).unwrap_or(text).chars().count();
    if (start.story, &start.path) == (end.story, &end.path) {
        return Paragraph {
            text: text.to_owned(),
            caret: chars(session.sel.focus.off),
            anchor: chars(session.sel.anchor.off),
        };
    }
    let before = chars(start.off);
    Paragraph {
        text: format!("{}\n", text.get(..start.off).unwrap_or(text)),
        caret: before.saturating_add(1),
        anchor: before,
    }
}

pub fn web_color(hex: &str) -> String {
    if hex.is_empty() || hex == "auto" {
        return String::new();
    }
    format!("#{}", hex.to_ascii_lowercase())
}

pub fn look(session: &Session) -> Look {
    let state = cached_state(session);
    let on = |name: &str| state.get(name).and_then(Value::as_bool).unwrap_or(false);
    let name = |name: &str| {
        let name = state.get(name).and_then(Value::as_str);
        name.unwrap_or_default().to_owned()
    };
    Look {
        bold: on("bold"),
        italic: on("italic"),
        underline: on("underline"),
        color: web_color(&name("color")),
        highlight: web_color(&name("highlight")),
        table: session.sel.focus.path.0.len() > 1,
        size: state.get("size").and_then(Value::as_f64).map_or(0.0, single),
        font: name("font"),
        ..paragraphs_look(session)
    }
}

pub fn style_look(sheet: &StyleSheet, style: &Style) -> Look {
    let shown = sheet.resolve_char(Some(&style.id), &CharProps::default());
    Look {
        style: style.name.clone(),
        font: shown.font,
        size: shown.size,
        bold: shown.bold,
        italic: shown.italic,
        ..Look::default()
    }
}

fn paragraphs_look(session: &Session) -> Look {
    let (start, end) = session.sel.ordered();
    let paths = session.doc.paths_between(&start, &end);
    let looks = paths.into_iter().take(PARAGRAPHS_LOOKED_AT).filter_map(|path| {
        let paragraph = session.doc.para(start.story, &path)?;
        Some(paragraph_look(session, &paragraph.props))
    });
    looks.reduce(|one, other| shared(one, &other)).unwrap_or_default()
}

fn paragraph_look(session: &Session, props: &ParaProps) -> Look {
    let styles = &session.doc.styles;
    let shown = styles.resolve_para(props);
    let level = shown.numbering.filter(|list| list.num != 0);
    let level = level.and_then(|list| session.doc.numbering.level(list.num, list.level));
    Look {
        bullets: level.is_some_and(|level| level.format == NumFormat::Bullet),
        style: styles
            .get(&shown.style)
            .map_or(shown.style, |style| style.name.clone()),
        align: Some(match shown.align.visual(shown.bidi) {
            Aligned::Left => Align::Left,
            Aligned::Center => Align::Center,
            Aligned::Right => Align::Right,
            Aligned::Justify | Aligned::Distribute => Align::Justify,
        }),
        ..Look::default()
    }
}

fn shared(one: Look, other: &Look) -> Look {
    Look {
        bullets: one.bullets && other.bullets,
        style: if one.style == other.style {
            one.style
        } else {
            String::new()
        },
        align: one.align.filter(|align| other.align == Some(*align)),
        ..one
    }
}
