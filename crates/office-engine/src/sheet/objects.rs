// SPDX-License-Identifier: LGPL-2.1-or-later
use super::ink::{opaque, translucent, Font, Ink, Line};
use gridcraft_chart::{render_sparkline_vector, HAlign, Measure, Prim, VAlign};
use gridcraft_engine::calc::evaluate;
use gridcraft_engine::core::Value;
use gridcraft_engine::model::{Chart, Sparkline, Workbook};
use kurbo::{Affine, BezPath, Circle, CircleSegment, Rect, Shape as _};

const CHART_FONT: &str = "Calibri";
const MOST_CHARACTERS: usize = 1024;
const MOST_POINTS: usize = 10_000;
const SPARKLINE_COLOUR: [u8; 3] = [0x15, 0x60, 0x82];
const SMOOTH: f64 = 0.1;

struct ChartFont;

impl Measure for ChartFont {
    fn text_width(&self, text: &str, size: f32, bold: bool) -> f32 {
        chart_line(text, size, bold).width as f32
    }
}

fn chart_line(text: &str, size: f32, bold: bool) -> Line {
    let font = Font {
        family: CHART_FONT,
        size: size.into(),
        bold,
        italic: false,
    };
    Line::set(text, &font, MOST_CHARACTERS)
}

pub fn chart_parts(book: &Workbook, sheet: usize, chart: &Chart) -> Vec<Prim> {
    let data = gridcraft_chart::resolve(book, sheet, chart);
    gridcraft_chart::render(chart, &data, chart.anchor.width, chart.anchor.height, &ChartFont)
}

pub fn paint_chart(ink: &mut Ink, parts: &[Prim], rect: Rect) {
    ink.within(Affine::translate((rect.x0, rect.y0)), |ink| {
        ink.rect(rect.with_origin((0.0, 0.0)), opaque([255; 3]));
        paint_parts(ink, parts);
    });
}

pub fn paint_sparkline(ink: &mut Ink, book: &Workbook, sheet: usize, sparkline: &Sparkline, rect: Rect) {
    let values: Vec<Option<f64>> = match evaluate(book, sheet, sparkline.cell, &sparkline.source) {
        Value::Array(values) => values.iter().take(MOST_POINTS).map(Value::as_f64).collect(),
        value => vec![value.as_f64()],
    };
    let [r, g, b] = sparkline.color.resolve(&book.theme).unwrap_or(SPARKLINE_COLOUR);
    let (width, height) = (rect.width() as f32, rect.height() as f32);
    let colour = [r, g, b, 255];
    let parts = render_sparkline_vector(sparkline.kind, &values, colour, sparkline.markers, width, height);
    ink.within(Affine::translate((rect.x0, rect.y0)), |ink| {
        paint_parts(ink, &parts)
    });
}

fn paint_parts(ink: &mut Ink, parts: &[Prim]) {
    for part in parts {
        if let Prim::Text { .. } = part {
            paint_label(ink, part);
            continue;
        }
        let (path, fill, stroke) = outline(part);
        if let Some(colour) = fill {
            ink.fill(&path, translucent(colour));
        }
        if let Some((colour, width)) = stroke {
            ink.stroke(&path, width.into(), translucent(colour));
        }
    }
}

type Outline = (BezPath, Option<[u8; 4]>, Option<([u8; 4], f32)>);

fn outline(part: &Prim) -> Outline {
    match part {
        Prim::Rect {
            x,
            y,
            w,
            h,
            fill,
            stroke,
            radius,
        } => {
            let rect = Rect::new((*x).into(), (*y).into(), (x + w).into(), (y + h).into());
            (
                rect.to_rounded_rect(f64::from(*radius)).to_path(SMOOTH),
                *fill,
                *stroke,
            )
        }
        Prim::Line {
            pts, color, width, ..
        } => (polygon(pts, false), None, Some((*color, *width))),
        Prim::Polygon { pts, fill, stroke } => (polygon(pts, true), Some(*fill), *stroke),
        Prim::Circle {
            cx,
            cy,
            r,
            fill,
            stroke,
        } => {
            let circle = Circle::new((f64::from(*cx), f64::from(*cy)), f64::from(*r));
            (circle.to_path(SMOOTH), *fill, *stroke)
        }
        Prim::Wedge {
            cx,
            cy,
            r_outer,
            r_inner,
            a0,
            a1,
            fill,
            stroke,
        } => {
            let wedge = CircleSegment::new(
                (f64::from(*cx), f64::from(*cy)),
                f64::from(*r_outer),
                f64::from(*r_inner),
                f64::from(*a0) - std::f64::consts::FRAC_PI_2,
                f64::from(a1 - a0),
            );
            (wedge.to_path(SMOOTH), Some(*fill), *stroke)
        }
        Prim::Text { .. } => (BezPath::new(), None, None),
    }
}

fn paint_label(ink: &mut Ink, part: &Prim) {
    let Prim::Text {
        x,
        y,
        text,
        size,
        color,
        bold,
        align,
        valign,
        rotation,
    } = part
    else {
        return;
    };
    let line = chart_line(text, *size, *bold);
    let dx = match align {
        HAlign::Left => 0.0,
        HAlign::Center => -line.width / 2.0,
        HAlign::Right => -line.width,
    };
    let dy = f64::from(*size)
        * match valign {
            VAlign::Top => 0.8,
            VAlign::Middle => 0.3,
            VAlign::Bottom => -0.2,
        };
    let at = Affine::translate((f64::from(*x), f64::from(*y)))
        * Affine::rotate(f64::from(*rotation))
        * Affine::translate((dx, dy));
    ink.line(&line, at, translucent(*color));
}

pub fn polygon(points: &[[f32; 2]], closed: bool) -> BezPath {
    let mut path = BezPath::new();
    for (i, point) in points.iter().enumerate() {
        let point = (f64::from(point[0]), f64::from(point[1]));
        if i == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
    if closed && !points.is_empty() {
        path.close_path();
    }
    path
}
