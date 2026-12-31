// SPDX-License-Identifier: LGPL-2.1-or-later
use super::ink::{opaque, Font, Ink, Line};
use super::objects::polygon;
use super::row::PIXELS_PER_POINT;
use super::wrap::wrap;
use gridcraft_engine::model::{Color, Shape, ShapeKind, ShapeTextAlign, ShapeTextAnchor, Workbook};
use kurbo::{Affine, BezPath, Ellipse, Rect, Shape as _};
use office_core::numbers::single;

const FONT: &str = "Calibri";
const FONT_POINTS: f32 = 11.0;
const PADDING: f64 = 6.0;
const MOST_CHARACTERS: usize = 1024;
const SMOOTH: f64 = 0.1;

pub fn paint_shape(ink: &mut Ink, book: &Workbook, shape: &Shape, rect: Rect) {
    let turn = Affine::rotate_about(f64::from(shape.rotation).to_radians(), rect.center());
    ink.within(turn, |ink| {
        if let Some(path) = shape_path(shape.kind, rect) {
            paint_body(ink, book, shape, &path);
        }
        if !matches!(shape.kind, ShapeKind::Icon | ShapeKind::Ink | ShapeKind::Equation) {
            ink.clipped(&rect, |ink| paint_shape_text(ink, book, shape, rect));
        }
    });
}

fn shape_path(kind: ShapeKind, rect: Rect) -> Option<BezPath> {
    match kind {
        ShapeKind::Rectangle | ShapeKind::TextBox => Some(rect.to_path(SMOOTH)),
        ShapeKind::RoundedRectangle => {
            let radius = rect.width().min(rect.height()) / 6.0;
            Some(rect.to_rounded_rect(radius).to_path(SMOOTH))
        }
        ShapeKind::Ellipse => Some(Ellipse::from_rect(rect).to_path(SMOOTH)),
        ShapeKind::Triangle => {
            let points = [(rect.center().x, rect.y0), (rect.x1, rect.y1), (rect.x0, rect.y1)];
            let points = points.map(|(x, y)| [single(x), single(y)]);
            Some(polygon(&points, true))
        }
        ShapeKind::Line | ShapeKind::Arrow => {
            let mut path = BezPath::new();
            path.move_to((rect.x0, rect.y0));
            path.line_to((rect.x1, rect.y1));
            Some(path)
        }
        ShapeKind::Icon | ShapeKind::Ink | ShapeKind::WordArt | ShapeKind::Equation => None,
    }
}

fn paint_body(ink: &mut Ink, book: &Workbook, shape: &Shape, path: &BezPath) {
    let open = matches!(shape.kind, ShapeKind::Line | ShapeKind::Arrow);
    if let Some(fill) = shape
        .fill
        .resolve(&book.theme)
        .filter(|_| !open && !shape.format.no_fill)
    {
        ink.fill(path, opaque(fill));
    }
    let auto_line = open.then_some([0; 3]);
    if let Some(line) = shape
        .line
        .resolve(&book.theme)
        .or(auto_line)
        .filter(|_| !shape.format.no_line)
    {
        ink.stroke(path, line_width(shape), opaque(line));
    }
}

pub fn line_width(shape: &Shape) -> f64 {
    shape.format.stroke_width_pt().unwrap_or(0.75) * PIXELS_PER_POINT
}

fn paint_shape_text(ink: &mut Ink, book: &Workbook, shape: &Shape, rect: Rect) {
    let format = &shape.format;
    let font = Font {
        family: format.font.as_deref().unwrap_or(FONT),
        size: f64::from(format.font_size.unwrap_or(FONT_POINTS)) * PIXELS_PER_POINT,
        bold: format.bold,
        italic: format.italic,
    };
    let text: String = shape.text.chars().take(MOST_CHARACTERS).collect();
    let boxed = shape.kind == ShapeKind::TextBox;
    let default = if boxed || shape.fill == Color::Auto {
        [0; 3]
    } else {
        [255; 3]
    };
    let colour = format
        .text_color
        .and_then(|c| c.resolve(&book.theme))
        .unwrap_or(default);
    let set = |line: &str| Line::set(line, &font, MOST_CHARACTERS);
    let room = rect.width() - 2.0 * PADDING;
    let lines: Vec<Line> = wrap(&text, room, |line| set(line).width)
        .iter()
        .map(|line| set(line))
        .collect();
    let height: f64 = lines.iter().map(Line::height).sum();
    let mut y = match format.anchor {
        Some(ShapeTextAnchor::Top) => rect.y0 + PADDING / 2.0,
        Some(ShapeTextAnchor::Bottom) => rect.y1 - PADDING / 2.0 - height,
        None if boxed => rect.y0 + PADDING / 2.0,
        _ => rect.center().y - height / 2.0,
    };
    for line in &lines {
        let x = match format.align {
            Some(ShapeTextAlign::Right) => rect.x1 - PADDING - line.width,
            Some(ShapeTextAlign::Center) => rect.center().x - line.width / 2.0,
            None if !boxed => rect.center().x - line.width / 2.0,
            _ => rect.x0 + PADDING,
        };
        ink.line(line, Affine::translate((x, y + line.up)), opaque(colour));
        y += line.height();
    }
}
