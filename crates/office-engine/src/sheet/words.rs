// SPDX-License-Identifier: LGPL-2.1-or-later
use super::cell::Cell;
use super::ink::{opaque, Font, Ink, Line};
use gridcraft_engine::core::Value;
use gridcraft_engine::model::{HAlign, Underline, VAlign, Workbook};
use gridcraft_engine::numfmt::format_general_fit_in;
use kurbo::{Affine, Rect};

pub const PIXELS_PER_POINT: f64 = 96.0 / 72.0;
const PADDING: f64 = 3.0;
const INDENT: f64 = 9.0;
const GENERAL_DIGITS: usize = 11;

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

    fn inner_width(&self) -> f64 {
        self.rect.width() - 2.0 * PADDING - self.icon_room()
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
            _ => self.rect.x0 + PADDING + indent + self.icon_room(),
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
