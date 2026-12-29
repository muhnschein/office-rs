// SPDX-License-Identifier: LGPL-2.1-or-later
use super::ink::{opaque, Font, Ink, Line};
use gridcraft_engine::cf::CfCache;
use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::model::{
    BorderStyle, Color, HAlign, PatternType, Sheet, Style, Underline, VAlign, Workbook,
};
use gridcraft_engine::numfmt::format_general_fit_in;
use kurbo::{Affine, Rect, Vec2};

pub const PIXELS_PER_POINT: f64 = 96.0 / 72.0;
const PADDING: f64 = 3.0;
const INDENT: f64 = 9.0;
const GENERAL_DIGITS: usize = 11;

pub struct Look {
    pub style: Style,
    fill: Option<[u8; 3]>,
    bar: Option<(f32, [u8; 3])>,
    hide_value: bool,
}

impl Look {
    pub fn of(book: &Workbook, index: usize, sheet: &Sheet, at: CellRef, cache: &mut CfCache) -> Look {
        let mut style = match sheet.table_at(at) {
            Some(table) => {
                let edges = cache.table_edges(sheet, table);
                gridcraft_engine::tables::table_cell_shown_style(book, index, table, edges, at)
            }
            None => book.styles.get(sheet.style_id(at)).clone(),
        };
        let conditional = cache.look(book, index, at);
        if let Some(extra) = conditional.as_ref().and_then(|look| look.style.as_ref()) {
            overlay(&mut style, extra);
        }
        let scale = conditional.as_ref().and_then(|look| look.scale_fill);
        Look {
            fill: scale.or_else(|| fill_colour(&style, book)),
            bar: conditional
                .as_ref()
                .and_then(|look| look.bar)
                .map(|(part, colour, _)| (part, colour)),
            hide_value: conditional.is_some_and(|look| look.hide_value),
            style,
        }
    }
}

fn overlay(style: &mut Style, extra: &Style) {
    if extra.fill.pattern != PatternType::None {
        style.fill = extra.fill;
    }
    if extra.font.color != Color::Auto {
        style.font.color = extra.font.color;
    }
    style.font.bold |= extra.font.bold;
    style.font.italic |= extra.font.italic;
}

fn fill_colour(style: &Style, book: &Workbook) -> Option<[u8; 3]> {
    let front = style.fill.fg.resolve(&book.theme);
    match style.fill.pattern {
        PatternType::None => None,
        PatternType::Solid => front,
        _ => {
            let front = front.unwrap_or([0; 3]);
            let back = style.fill.bg.resolve(&book.theme).unwrap_or([255; 3]);
            let mix = |i: usize| ((u16::from(front[i]) + u16::from(back[i]) * 3) / 4) as u8;
            Some([mix(0), mix(1), mix(2)])
        }
    }
}

pub struct Cell {
    pub at: CellRef,
    pub rect: Rect,
    pub look: Look,
    pub merged: bool,
}

pub struct Room {
    pub left: f64,
    pub right: f64,
}

struct Lines {
    lines: Vec<Line>,
    colour: [u8; 3],
    align: HAlign,
    may_spill: bool,
}

impl Lines {
    fn widest(&self) -> f64 {
        self.lines.iter().map(|line| line.width).fold(0.0, f64::max)
    }
}

impl Cell {
    pub fn paint_ground(&self, ink: &mut Ink) {
        if let Some(fill) = self.look.fill {
            ink.rect(self.rect, opaque(fill));
        }
        if let Some((part, colour)) = self.look.bar {
            let r = self.rect.inset(-2.0);
            let end = r.x0 + r.width() * f64::from(part);
            ink.rect(Rect::new(r.x0, r.y0, end, r.y1), opaque(colour));
        }
    }

    pub fn paint_text(
        &self,
        ink: &mut Ink,
        book: &Workbook,
        value: &Value,
        most: usize,
        room: impl FnOnce() -> Room,
    ) {
        if self.look.hide_value {
            return;
        }
        let Some(text) = self.lines(book, value, most) else {
            return;
        };
        let clip = if text.may_spill && text.widest() > self.inner_width() {
            self.spill(&text, &room())
        } else {
            self.rect
        };
        ink.clipped(&clip, |ink| self.paint_lines(ink, &text));
    }

    pub fn paint_borders(&self, ink: &mut Ink, book: &Workbook) {
        let (borders, r) = (&self.look.style.borders, self.rect);
        for (line, x0, y0, x1, y1) in [
            (&borders.left, r.x0, r.y0, r.x0, r.y1),
            (&borders.right, r.x1, r.y0, r.x1, r.y1),
            (&borders.top, r.x0, r.y0, r.x1, r.y0),
            (&borders.bottom, r.x0, r.y1, r.x1, r.y1),
        ] {
            let colour = opaque(line.color.resolve(&book.theme).unwrap_or([0; 3]));
            for (shift, width) in strokes(line.style) {
                let half = width / 2.0;
                let (dx, dy) = if x0 == x1 { (*shift, 0.0) } else { (0.0, *shift) };
                let stroke = Rect::new(x0 - half, y0 - half, x1 + half, y1 + half);
                ink.rect(stroke + Vec2::new(dx, dy), colour);
            }
        }
    }

    fn inner_width(&self) -> f64 {
        self.rect.width() - 2.0 * PADDING
    }

    fn lines(&self, book: &Workbook, value: &Value, most: usize) -> Option<Lines> {
        let style = &self.look.style;
        let shown = gridcraft_engine::display::format(value, style.num_fmt.as_str(), book);
        if shown.text.is_empty() {
            return None;
        }
        let font = Font {
            family: &style.font.name,
            size: f64::from(style.font.size) * PIXELS_PER_POINT,
            bold: style.font.bold,
            italic: style.font.italic,
        };
        let set = |text: &str| Line::set(text, &font, most);
        let number = value.as_f64().filter(|_| matches!(value, Value::Number(_)));
        let wraps = style.align.wrap && number.is_none();
        let mut lines = if wraps {
            let short: String = shown.text.chars().take(most).collect();
            wrap(&short, self.inner_width(), |text| set(text).width)
                .iter()
                .map(|text| set(text))
                .collect()
        } else {
            vec![set(&shown.text.replace('\n', " "))]
        };
        if let Some(number) = number.filter(|_| lines[0].width > self.inner_width() + 1.0) {
            let digit = set("0").width.max(1.0);
            lines = vec![set(&self.narrow_number(number, digit, book))];
        }
        let colour = shown.color.and_then(|colour| colour.rgb());
        Some(Lines {
            lines,
            colour: colour
                .or_else(|| style.font.color.resolve(&book.theme))
                .unwrap_or([0; 3]),
            align: alignment(style.align.h, value, shown.numeric),
            may_spill: number.is_none() && !wraps && !self.merged,
        })
    }

    fn narrow_number(&self, number: f64, digit: f64, book: &Workbook) -> String {
        let fit = (self.inner_width() / digit).floor().max(1.0) as usize;
        let general = self.look.style.num_fmt.as_str() == "General";
        general
            .then(|| format_general_fit_in(number, fit.min(GENERAL_DIGITS), book.region))
            .flatten()
            .unwrap_or_else(|| "#".repeat(fit))
    }

    fn spill(&self, text: &Lines, room: &Room) -> Rect {
        let need = text.widest() + 2.0 * PADDING;
        let mut clip = self.rect;
        if matches!(text.align, HAlign::Left | HAlign::Center) {
            clip.x1 = clip.x1.max((self.rect.x0 + need).min(room.right));
        }
        if matches!(text.align, HAlign::Right | HAlign::Center) {
            clip.x0 = clip.x0.min((self.rect.x1 - need).max(room.left));
        }
        clip
    }

    fn paint_lines(&self, ink: &mut Ink, text: &Lines) {
        let style = &self.look.style;
        let colour = opaque(text.colour);
        let pitch = text.lines[0].height();
        let block = pitch * text.lines.len() as f64;
        let top = match style.align.v {
            VAlign::Top => self.rect.y0 + 1.0,
            VAlign::Center | VAlign::Distributed | VAlign::Justify => self.rect.center().y - block / 2.0,
            VAlign::Bottom => self.rect.y1 - block - 1.0,
        };
        let turn = style.align.rotation;
        if turn != 0 && (-90..=90).contains(&turn) {
            let at = (
                self.rect.center().x + text.lines[0].up / 3.0,
                self.rect.y1 - PADDING,
            );
            let turned = Affine::translate(at) * Affine::rotate(-f64::from(turn).to_radians());
            ink.line(&text.lines[0], turned, colour);
            return;
        }
        for (i, line) in text.lines.iter().enumerate() {
            let (x, y) = (
                self.line_start(line, text.align),
                top + line.up + pitch * i as f64,
            );
            ink.line(line, Affine::translate((x, y)), colour);
            if style.font.underline != Underline::None {
                ink.rect(Rect::new(x, y + 1.5, x + line.width, y + 2.5), colour);
            }
            if style.font.strike {
                let middle = y - line.up * 0.3;
                ink.rect(Rect::new(x, middle, x + line.width, middle + 1.0), colour);
            }
        }
    }

    fn line_start(&self, line: &Line, align: HAlign) -> f64 {
        let indent = f64::from(self.look.style.align.indent) * INDENT;
        match align {
            HAlign::Right => self.rect.x1 - PADDING - line.width - indent,
            HAlign::Center | HAlign::CenterAcross | HAlign::Distributed => {
                self.rect.center().x - line.width / 2.0
            }
            _ => self.rect.x0 + PADDING + indent,
        }
    }
}

fn alignment(asked: HAlign, value: &Value, numeric: bool) -> HAlign {
    match (asked, value) {
        (HAlign::General, _) if numeric => HAlign::Right,
        (HAlign::General, Value::Bool(_) | Value::Error(_)) => HAlign::Center,
        (HAlign::General, _) => HAlign::Left,
        _ => asked,
    }
}

fn strokes(style: BorderStyle) -> &'static [(f64, f64)] {
    match style {
        BorderStyle::None => &[],
        BorderStyle::Hair => &[(0.0, 0.5)],
        BorderStyle::Medium
        | BorderStyle::MediumDashed
        | BorderStyle::MediumDashDot
        | BorderStyle::MediumDashDotDot => &[(0.0, 2.0)],
        BorderStyle::Thick => &[(0.0, 3.0)],
        BorderStyle::Double => &[(-1.0, 1.0), (1.0, 1.0)],
        _ => &[(0.0, 1.0)],
    }
}

pub fn wrap(text: &str, room: f64, measure: impl Fn(&str) -> f64) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_inclusive(' ') {
            let joined = format!("{line}{word}");
            if line.is_empty() || measure(joined.trim_end()) <= room {
                line = joined;
            } else {
                lines.push(line.trim_end().to_owned());
                line = word.to_owned();
            }
        }
        lines.push(line.trim_end().to_owned());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_wrap_where_the_room_ends() {
        let lines = wrap("one two three\nfour", 7.0, |text| text.chars().count() as f64);
        assert_eq!(lines, ["one two", "three", "four"]);
    }

    #[test]
    fn a_word_wider_than_the_room_gets_its_own_line() {
        let lines = wrap("a incomprehensible b", 5.0, |text| text.chars().count() as f64);
        assert_eq!(lines, ["a", "incomprehensible", "b"]);
    }

    #[test]
    fn numbers_go_right_and_text_goes_left_unless_asked() {
        assert_eq!(
            alignment(HAlign::General, &Value::Number(1.0), true),
            HAlign::Right
        );
        assert_eq!(
            alignment(HAlign::General, &Value::Bool(true), false),
            HAlign::Center
        );
        assert_eq!(
            alignment(HAlign::General, &Value::Text("a".into()), false),
            HAlign::Left
        );
        assert_eq!(
            alignment(HAlign::Center, &Value::Number(1.0), true),
            HAlign::Center
        );
    }
}
