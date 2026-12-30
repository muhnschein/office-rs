// SPDX-License-Identifier: LGPL-2.1-or-later
use super::cell::{wrap, PIXELS_PER_POINT};
use super::ink::{opaque, translucent, Font, Ink, Line};
use gridcraft_chart::{
    render_sparkline_vector, render_with_labels, resolve, ChartLabels, HAlign, Measure, Prim, VAlign,
};
use gridcraft_engine::calc::evaluate;
use gridcraft_engine::core::Value;
use gridcraft_engine::model::{
    Chart, Color, Shape, ShapeKind, ShapeTextAlign, ShapeTextAnchor, Sparkline, Workbook,
};
use kurbo::{Affine, BezPath, Circle, CircleSegment, Ellipse, Rect, Shape as _};

const CHART_FONT: &str = "Calibri";
const MOST_CHARACTERS: usize = 1024;
const MOST_POINTS: usize = 10_000;
const SPARKLINE_COLOUR: [u8; 3] = [0x15, 0x60, 0x82];
const SMOOTH: f64 = 0.1;
const SHAPE_FONT_POINTS: f32 = 11.0;
const SHAPE_PADDING: f64 = 6.0;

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
    let data = resolve(book, sheet, chart);
    let (width, height) = (chart.anchor.width, chart.anchor.height);
    render_with_labels(
        chart,
        &data,
        width,
        height,
        &ChartFont,
        &ChartLabels::for_workbook(book),
    )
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

fn polygon(points: &[[f32; 2]], closed: bool) -> BezPath {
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
            let points = points.map(|(x, y)| [x as f32, y as f32]);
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
        family: format.font.as_deref().unwrap_or(CHART_FONT),
        size: f64::from(format.font_size.unwrap_or(SHAPE_FONT_POINTS)) * PIXELS_PER_POINT,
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
    let room = rect.width() - 2.0 * SHAPE_PADDING;
    let lines: Vec<Line> = wrap(&text, room, |line| set(line).width)
        .iter()
        .map(|line| set(line))
        .collect();
    let height: f64 = lines.iter().map(Line::height).sum();
    let mut y = match format.anchor {
        Some(ShapeTextAnchor::Top) => rect.y0 + SHAPE_PADDING / 2.0,
        Some(ShapeTextAnchor::Bottom) => rect.y1 - SHAPE_PADDING / 2.0 - height,
        None if boxed => rect.y0 + SHAPE_PADDING / 2.0,
        _ => rect.center().y - height / 2.0,
    };
    for line in &lines {
        let x = match format.align {
            Some(ShapeTextAlign::Right) => rect.x1 - SHAPE_PADDING - line.width,
            Some(ShapeTextAlign::Center) => rect.center().x - line.width / 2.0,
            None if !boxed => rect.center().x - line.width / 2.0,
            _ => rect.x0 + SHAPE_PADDING,
        };
        ink.line(line, Affine::translate((x, y + line.up)), opaque(colour));
        y += line.height();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gridcraft_engine::core::{region, CellRef};
    use gridcraft_engine::Session;

    fn book() -> Workbook {
        let bytes = include_bytes!("../../../../tests/documents/charts.xlsx");
        let base64 = gridcraft_engine::io::base64_encode(bytes);
        let file = serde_json::json!({"name": "charts.xlsx", "base64": base64, "readOnly": true});
        let mut session = Session::new();
        session.execute("file.open", file).unwrap();
        session.doc().unwrap().wb.as_ref().clone()
    }

    fn turned_labels(book: &Workbook, chart: usize) -> Vec<(String, f32)> {
        chart_parts(book, 0, &book.sheets[0].charts[chart])
            .into_iter()
            .filter_map(|part| match part {
                Prim::Text { text, rotation, .. } => Some((text, rotation)),
                _ => None,
            })
            .collect()
    }

    fn labels(book: &Workbook, chart: usize) -> Vec<String> {
        let turned = turned_labels(book, chart);
        turned.into_iter().map(|(text, _)| text).collect()
    }

    #[test]
    fn labels_asked_for_one_series_show_what_it_asks_and_spare_the_others() {
        let shown = labels(&book(), 0);
        let named = |name: &str| shown.iter().filter(|text| *text == name).count();
        assert_eq!((named("Bread"), named("Soup")), (3, 0), "{shown:?}");
    }

    #[test]
    fn labels_without_an_angle_of_their_own_are_level() {
        let shown = turned_labels(&book(), 0);
        let level = |(text, angle): &&(String, f32)| text == "Bread" && *angle == 0.0;
        assert_eq!(shown.iter().filter(level).count(), 3, "{shown:?}");
    }

    #[test]
    fn a_long_series_name_is_cut_before_each_label_repeats_it() {
        let mut book = book();
        let name = Value::Text("é".repeat(20_000).into());
        book.sheet_mut(0).unwrap().set_value(CellRef::new(0, 1), name);
        let longest = labels(&book, 0).iter().map(|text| text.chars().count()).max();
        assert_eq!(longest, Some(255));
    }

    #[test]
    fn axis_labels_follow_the_workbooks_dates_and_region() {
        let mut book = book();
        let years = labels(&book, 1);
        assert!(years.contains(&"2028".to_owned()), "{years:?}");
        assert!(!years.contains(&"2024".to_owned()), "{years:?}");
        book.region = region::lookup("de-DE");
        let sheet = book.sheet_mut(0).unwrap();
        for (row, value) in [(1, 0.5), (2, 1.0), (3, 1.5)] {
            for column in [1, 2] {
                sheet.set_value(CellRef::new(row, column), Value::Number(value));
            }
        }
        let decimals = labels(&book, 0);
        assert!(decimals.contains(&"0,4".to_owned()), "{decimals:?}");
    }

    #[test]
    fn labels_of_a_scatter_chart_show_the_x_values_of_their_own_series() {
        let mut book = book();
        let chart = &mut book.sheet_mut(0).unwrap().charts[0];
        chart.kind = gridcraft_engine::model::ChartKind::Scatter;
        for (series, x) in chart
            .series
            .iter_mut()
            .zip(["Meals!$B$2:$B$4", "Meals!$D$2:$D$4"])
        {
            series.categories = Some(x.to_owned());
        }
        let mut asked = chart.series[0].labels.unwrap();
        (asked.series_name, asked.category_name) = (true, true);
        chart.series[1].labels = Some(asked);
        let shown = labels(&book, 0);
        for label in ["Soup, 2027", "Soup, 2028", "Soup, 2029"] {
            assert!(shown.contains(&label.to_owned()), "{shown:?}");
        }
    }
}
