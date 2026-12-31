// SPDX-License-Identifier: LGPL-2.1-or-later
use super::cell::Cell;
use super::ink::{opaque, Ink};
use super::row::{Row, Words};
use super::script::runs_backwards;
use super::wrap::ranges;
use gridcraft_engine::core::Value;
use gridcraft_engine::model::{HAlign, ReadingOrder, TextRun, VAlign, Workbook};
use gridcraft_engine::numfmt::{format_general_fit_in, FormatColor, Formatted};
use kurbo::{Affine, Point, Rect, Vec2};
use office_core::numbers::whole;
use unicode_segmentation::UnicodeSegmentation;

const PADDING: f64 = 2.5;
const INDENT: f64 = 9.0;
const GENERAL_DIGITS: usize = 11;
const NARROWEST: f64 = 0.93;
const SMALLEST: f64 = 0.05;
const STACKED: i16 = 255;

pub struct Room {
    pub left: f64,
    pub right: f64,
    pub across: f64,
    pub lines: Vec<GridLine>,
}

pub struct GridLine {
    pub x: f64,
    pub pixels: Rect,
}

#[derive(Clone, Copy)]
pub struct Content<'a> {
    pub book: &'a Workbook,
    pub value: &'a Value,
    pub runs: Option<&'a [TextRun]>,
    pub most: usize,
    pub mirrored: bool,
    pub button: Option<Rect>,
}

struct Block {
    rows: Vec<Row>,
    align: HAlign,
}

impl Block {
    fn width(&self) -> f64 {
        self.rows.iter().map(|row| row.width).fold(0.0, f64::max)
    }

    fn height(&self) -> f64 {
        self.rows.iter().map(Row::height).sum()
    }
}

impl Cell {
    pub fn paint_text(&self, ink: &mut Ink, content: Content, room: &impl Fn() -> Room) {
        if self.look.hide_value {
            return;
        }
        let format = self.look.style.num_fmt.as_str();
        let shown = gridcraft_engine::display::format(content.value, format, content.book);
        let text = self.one_text(&shown.text, content);
        if text.is_empty() {
            return;
        }
        let words = self.words(&text, &shown, content);
        let align = self.alignment(content.value, &shown, words.backwards && !content.mirrored);
        match self.look.style.align.rotation {
            0 => self.paint_level(ink, content, &shown, &words, align, room),
            STACKED => self.paint_stacked(ink, &words, align),
            turn => self.paint_turned(ink, &words, align, turn),
        }
    }

    fn one_text(&self, text: &str, content: Content) -> String {
        let short = text.chars().take(content.most);
        if self.wraps(content.value) {
            short.collect()
        } else {
            short.map(|c| if c == '\n' { ' ' } else { c }).collect()
        }
    }

    fn wraps(&self, value: &Value) -> bool {
        let align = &self.look.style.align;
        let asked = align.wrap || matches!(align.h, HAlign::Justify | HAlign::Distributed);
        asked && !matches!(value, Value::Number(_))
    }

    fn words<'a>(&'a self, text: &'a str, shown: &Formatted, content: Content<'a>) -> Words<'a> {
        let theme = &content.book.theme;
        let style = &self.look.style;
        let backwards = match style.align.reading_order.unwrap_or_default() {
            ReadingOrder::LeftToRight => false,
            ReadingOrder::RightToLeft => true,
            ReadingOrder::Context => runs_backwards(text),
        };
        let whole = |value: &Value| matches!(value, Value::Text(all) if **all == *shown.text);
        let words = match content.runs.filter(|_| whole(content.value)) {
            Some(runs) => Words::mixed(text, backwards, &style.font, runs, theme),
            None => Words::plain(text, backwards, &style.font, theme),
        };
        words.coloured(shown.color.and_then(FormatColor::rgb))
    }

    fn alignment(&self, value: &Value, shown: &Formatted, backwards: bool) -> HAlign {
        match (self.look.style.align.h, value) {
            (HAlign::General, _) if shown.numeric => HAlign::Right,
            (HAlign::General, Value::Bool(_) | Value::Error(_)) => HAlign::Center,
            (HAlign::General, _) if backwards => HAlign::Right,
            (HAlign::General, _) => HAlign::Left,
            (asked, _) => asked,
        }
    }

    fn indent(&self, align: HAlign) -> f64 {
        match align {
            HAlign::Center | HAlign::CenterAcross => 0.0,
            _ => f64::from(self.look.style.align.indent) * INDENT,
        }
    }

    fn inner_width(&self, align: HAlign, place: Rect) -> f64 {
        let taken = 2.0 * PADDING + self.icon_room() + self.indent(align);
        (place.width() - taken).max(1.0)
    }

    fn paint_level(
        &self,
        ink: &mut Ink,
        content: Content,
        shown: &Formatted,
        words: &Words,
        align: HAlign,
        room: &impl Fn() -> Room,
    ) {
        let (wraps, shrinks) = (self.wraps(content.value), self.shrinks());
        let number = match content.value {
            Value::Number(number) => Some(*number),
            _ => None,
        };
        let mut place = self.rect;
        let mut beside = (align == HAlign::CenterAcross).then(room);
        if let Some(room) = &beside {
            place.x1 = place.x1.max(room.across);
        }
        let set = |place: Rect| {
            let inner = self.inner_width(align, place);
            let rows = self.rows(content, shown, words, align, inner);
            (inner, Block { rows, align })
        };
        let (mut inner, mut block) = set(place);
        if let Some(left) = self.left_of_button(&block, place, content.button) {
            let narrower = set(left);
            if number.is_none() || shrinks || narrower.1.width() * NARROWEST <= narrower.0 {
                (place, (inner, block)) = (left, narrower);
            }
        }
        if let Some(number) = number.filter(|_| !shrinks && block.width() * NARROWEST > inner) {
            block.rows = vec![self.narrow_number(number, words, inner, content.book)];
        }
        let width = block.width();
        let mut free = place;
        if number.is_none() && !wraps && !self.merged && width > inner {
            let room = beside.get_or_insert_with(room);
            free.x0 = free.x0.min(room.left);
            free.x1 = free.x1.max(room.right);
        }
        let (scale, limit) = match (shrinks, wraps) {
            (true, _) => ((inner / width).clamp(SMALLEST, 1.0), f64::INFINITY),
            (_, true) => (1.0, inner),
            _ => (1.0, self.limit(&block, place, free)),
        };
        if let Some(room) = beside {
            let width = (width * scale).min(limit);
            let start = self.row_start(width, align, place);
            hide_grid(ink, &room.lines, start.max(free.x0), (start + width).min(free.x1));
        }
        self.place(ink, &block, place, scale, limit, free);
    }

    fn left_of_button(&self, block: &Block, place: Rect, button: Option<Rect>) -> Option<Rect> {
        let button = button.filter(|_| matches!(block.align, HAlign::Right | HAlign::Center))?;
        let width = block.width();
        let covered = self.row_start(width, block.align, place) + width > button.x0;
        covered.then(|| Rect::new(place.x0, place.y0, button.x0, place.y1))
    }

    fn shrinks(&self) -> bool {
        self.look.style.align.shrink && !self.look.style.align.wrap
    }

    fn rows(
        &self,
        content: Content,
        shown: &Formatted,
        words: &Words,
        align: HAlign,
        inner: f64,
    ) -> Vec<Row> {
        if self.wraps(content.value) {
            return wrapped(words, inner / NARROWEST);
        }
        vec![match shown.fill {
            _ if align == HAlign::Fill => repeated(words, inner, content.most),
            Some((fill, at)) => spread(words, fill, at, inner, content.most),
            None => words.all(),
        }]
    }

    fn narrow_number(&self, number: f64, words: &Words, inner: f64, book: &Workbook) -> Row {
        let room = |letter: &str, part: f64| {
            let width = words.with(letter).all().width.max(1.0) * part;
            whole((inner / width).floor().max(1.0))
        };
        let general = self.look.style.num_fmt.as_str() == "General";
        let short = general
            .then(|| {
                let digits = room("0", NARROWEST).min(GENERAL_DIGITS);
                format_general_fit_in(number, digits, book.region)
            })
            .flatten();
        let text = short.unwrap_or_else(|| "#".repeat(room("#", 1.0)));
        words.with(&text).all()
    }

    fn limit(&self, block: &Block, place: Rect, free: Rect) -> f64 {
        let width = block.width();
        let start = self.row_start(width, block.align, place);
        let (left, right) = (free.x0 + PADDING - start, start + width + PADDING - free.x1);
        let centred = matches!(
            block.align,
            HAlign::Center | HAlign::CenterAcross | HAlign::Distributed
        );
        let room = width - left.max(right) * if centred { 2.0 } else { 1.0 };
        if width * NARROWEST <= room {
            room
        } else {
            f64::INFINITY
        }
    }

    fn place(&self, ink: &mut Ink, block: &Block, place: Rect, scale: f64, limit: f64, free: Rect) {
        let height = block.height() * scale;
        let mut y = match self.look.style.align.v {
            VAlign::Top => place.y0 + 1.0,
            VAlign::Center | VAlign::Distributed | VAlign::Justify => place.center().y - height / 2.0,
            VAlign::Bottom => place.y1 - height - 1.0,
        };
        ink.clipped(&free, |ink| {
            for row in &block.rows {
                let width = (row.width * scale).min(limit);
                let narrow = if row.width > 0.0 { width / row.width } else { scale };
                let x = self.row_start(width, block.align, place);
                let at = Affine::translate((x, y + row.up * scale));
                row.paint(ink, at.pre_scale_non_uniform(narrow, scale));
                y += row.height() * scale;
            }
        });
    }

    fn row_start(&self, width: f64, align: HAlign, place: Rect) -> f64 {
        match align {
            HAlign::Right => place.x1 - PADDING - width - self.indent(align),
            HAlign::Center | HAlign::CenterAcross | HAlign::Distributed => place.center().x - width / 2.0,
            _ => place.x0 + PADDING + self.indent(align) + self.icon_room(),
        }
    }

    fn paint_stacked(&self, ink: &mut Ink, words: &Words, align: HAlign) {
        let letters = words
            .text
            .grapheme_indices(true)
            .filter(|(_, letter)| !letter.trim().is_empty());
        let block = Block {
            rows: letters
                .map(|(at, letter)| words.row(at..at.saturating_add(letter.len())))
                .collect(),
            align: match self.look.style.align.h {
                HAlign::General => HAlign::Center,
                _ => align,
            },
        };
        self.place(ink, &block, self.rect, 1.0, f64::INFINITY, self.rect);
    }

    fn paint_turned(&self, ink: &mut Ink, words: &Words, align: HAlign, turn: i16) {
        let upright = turn.abs() >= 90;
        let room = if upright && self.look.style.align.wrap {
            (self.rect.height() - 2.0 * PADDING).max(1.0) / NARROWEST
        } else {
            f64::INFINITY
        };
        let block = Block {
            rows: wrapped(words, room),
            align,
        };
        let size = Rect::new(0.0, 0.0, block.width(), block.height());
        let turned = Affine::rotate(-f64::from(turn.clamp(-90, 90)).to_radians());
        let bounds = turned.transform_rect_bbox(size);
        let corner = Point::new(
            self.row_start(bounds.width(), align, self.rect),
            self.turned_top(bounds.height()),
        );
        let clip = if upright {
            self.rect
        } else {
            self.rect.union(Rect::new(
                corner.x,
                self.rect.y0,
                corner.x + bounds.width(),
                self.rect.y1,
            ))
        };
        let at = turned.then_translate(Vec2::new(corner.x - bounds.x0, corner.y - bounds.y0));
        ink.clipped(&clip, |ink| {
            let mut y = 0.0;
            for row in &block.rows {
                row.paint(ink, at.pre_translate(Vec2::new(0.0, y + row.up)));
                y += row.height();
            }
        });
    }

    fn turned_top(&self, height: f64) -> f64 {
        match self.look.style.align.v {
            VAlign::Top => self.rect.y0 + PADDING,
            VAlign::Center | VAlign::Distributed | VAlign::Justify => self.rect.center().y - height / 2.0,
            VAlign::Bottom => self.rect.y1 - PADDING - height,
        }
    }
}

fn hide_grid(ink: &mut Ink, lines: &[GridLine], start: f64, end: f64) {
    ink.in_pixels(|ink| {
        for line in lines.iter().filter(|line| start < line.x && line.x < end) {
            ink.rect(line.pixels, opaque([255; 3]));
        }
    });
}

fn wrapped(words: &Words, room: f64) -> Vec<Row> {
    ranges(words.text, room, |line| words.row(line).width)
        .into_iter()
        .map(|line| words.row(line))
        .collect()
}

fn repeated(words: &Words, inner: f64, most: usize) -> Row {
    let width = words.all().width.max(1.0);
    let most = most.checked_div(words.text.chars().count()).unwrap_or(most);
    let times = whole((inner / width).floor()).clamp(1, most.max(1));
    words.with(&words.text.repeat(times)).all()
}

fn spread(words: &Words, fill: char, at: usize, inner: f64, most: usize) -> Row {
    let at = at.min(words.text.len());
    let at = (0..=at)
        .rev()
        .find(|at| words.text.is_char_boundary(*at))
        .unwrap_or(0);
    let (mut row, tail) = (words.row(0..at), words.row(at..words.text.len()));
    let start = row.width;
    let gap = inner - start - tail.width;
    if fill != ' ' && gap > 0.0 {
        let one = words.with(fill.encode_utf8(&mut [0; 4])).all().width.max(1.0);
        let times = whole((gap / one).floor()).min(most);
        row.join(words.with(&fill.to_string().repeat(times)).all(), start);
    }
    row.join(tail, start + gap.max(0.0));
    row
}
