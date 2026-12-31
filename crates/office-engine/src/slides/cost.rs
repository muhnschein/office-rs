// SPDX-License-Identifier: LGPL-2.1-or-later
use deckcraft_engine::model::chart::{Chart, Series};
use deckcraft_engine::model::table::Cell;
use deckcraft_engine::model::text::{Paragraph, Run, TextBody};
use deckcraft_engine::model::{InkStroke, Presentation, Shape, ShapeKind, Slide, Table};
use deckcraft_engine::undo_cost;
use std::collections::HashSet;
use std::mem::size_of;
use std::sync::Arc;

const DEEPEST_GROUP: usize = 64;

pub fn cost(old: &Presentation, newer: &Presentation) -> usize {
    let kept: HashSet<_> = newer.slides.iter().map(Arc::as_ptr).collect();
    let gone = old
        .slides
        .iter()
        .filter(|slide| !kept.contains(&Arc::as_ptr(slide)));
    let gone = gone.map(|slide| slide_cost(slide)).sum();
    undo_cost(old, newer).saturating_add(gone)
}

fn slide_cost(slide: &Slide) -> usize {
    [
        size_of::<Slide>(),
        text_cost(&slide.notes),
        shapes_cost(&slide.shapes, 0),
    ]
    .iter()
    .sum()
}

fn shapes_cost(shapes: &[Shape], depth: usize) -> usize {
    shapes.iter().map(|shape| shape_cost(shape, depth)).sum()
}

fn shape_cost(shape: &Shape, depth: usize) -> usize {
    let inside = match &shape.kind {
        ShapeKind::Group { children, .. } if depth < DEEPEST_GROUP => {
            shapes_cost(children, depth.saturating_add(1))
        }
        ShapeKind::Table(table) => table_cost(table),
        ShapeKind::Chart(chart) => chart_cost(chart),
        ShapeKind::Ink { strokes } => strokes.iter().map(stroke_cost).sum(),
        ShapeKind::Opaque { xml, .. } => xml.len(),
        _ => 0,
    };
    let text = shape.text.as_ref().map_or(0, text_cost);
    [size_of::<Shape>(), text, inside].iter().sum()
}

fn stroke_cost(stroke: &InkStroke) -> usize {
    size_of::<InkStroke>().saturating_add(size_of_val(stroke.points.as_slice()))
}

fn table_cost(table: &Table) -> usize {
    let cells = table.rows.iter().flat_map(|row| &row.cells);
    cells
        .map(|cell| size_of::<Cell>().saturating_add(text_cost(&cell.text)))
        .sum()
}

fn chart_cost(chart: &Chart) -> usize {
    let raw = chart.raw.as_ref().map_or(0, String::len);
    let parts = chart.kept.parts.iter().map(|part| part.bytes.len()).sum();
    let labels = chart
        .categories
        .iter()
        .map(|label| size_of::<String>().saturating_add(label.len()))
        .sum();
    let series = chart.series.iter().map(series_cost).sum();
    [size_of::<Chart>(), raw, parts, labels, series].iter().sum()
}

fn series_cost(series: &Series) -> usize {
    let numbers = [&series.values, &series.x_values, &series.sizes];
    let numbers = numbers
        .iter()
        .map(|numbers| size_of_val(numbers.as_slice()))
        .sum();
    let fills = size_of_val(series.point_fills.as_slice());
    [size_of::<Series>(), numbers, fills].iter().sum()
}

fn text_cost(text: &TextBody) -> usize {
    let paragraphs = text.paragraphs.iter().map(paragraph_cost).sum();
    size_of_val(text.list_style.levels.as_slice()).saturating_add(paragraphs)
}

fn paragraph_cost(paragraph: &Paragraph) -> usize {
    let runs = paragraph
        .runs
        .iter()
        .map(|run| size_of::<Run>().saturating_add(run.text.len()))
        .sum();
    size_of::<Paragraph>().saturating_add(runs)
}

#[cfg(test)]
mod tests {
    use super::{cost, shapes_cost, DEEPEST_GROUP};
    use deckcraft_engine::model::chart::{Chart, ChartKept, ChartPart, Series};
    use deckcraft_engine::model::table::{Cell, Row};
    use deckcraft_engine::model::text::TextBody;
    use deckcraft_engine::model::{Fill, InkStroke, Presentation, Shape, ShapeKind, Slide, Table, Xfrm};
    use std::mem::size_of;
    use std::sync::Arc;

    const LONG: usize = 100_000;

    fn cost_of(kind: ShapeKind) -> usize {
        let shape = Shape {
            kind,
            ..Shape::default()
        };
        let slide = Slide {
            shapes: vec![shape],
            ..Slide::default()
        };
        let deck = Presentation {
            slides: vec![Arc::new(slide)],
            ..Presentation::default()
        };
        cost(&deck, &Presentation::default())
    }

    fn table(letters: usize) -> ShapeKind {
        let cell = Cell {
            text: TextBody::from_text(&"x".repeat(letters)),
            ..Cell::default()
        };
        ShapeKind::Table(Table {
            rows: vec![Row {
                cells: vec![cell],
                ..Row::default()
            }],
            ..Table::default()
        })
    }

    fn chart(change: impl Fn(&mut Chart)) -> ShapeKind {
        let mut chart = Chart {
            series: Vec::new(),
            categories: Vec::new(),
            ..Chart::default()
        };
        change(&mut chart);
        ShapeKind::Chart(chart.into())
    }

    fn series(change: impl Fn(&mut Series)) -> ShapeKind {
        chart(|chart| {
            let mut series = Series::default();
            change(&mut series);
            chart.series.push(series);
        })
    }

    #[test]
    fn a_step_weighs_what_its_slide_holds() {
        let group = ShapeKind::Group {
            children: vec![Shape {
                kind: table(LONG),
                ..Shape::default()
            }],
            child: Xfrm::default(),
        };
        let opaque = ShapeKind::Opaque {
            xml: "x".repeat(LONG),
            preview: None,
            label: String::new(),
            parts: Vec::new(),
        };
        let part = || ChartPart {
            name: String::new(),
            content_type: String::new(),
            bytes: vec![0; LONG],
            native_entry: None,
        };
        let numbers = LONG * size_of::<Option<f64>>();
        let fills = 100 * size_of::<(usize, Fill)>();
        let stroke = InkStroke {
            points: vec![(0.0, 0.0, 0.5); LONG],
            ..InkStroke::default()
        };
        let strokes = vec![stroke];
        let points = LONG * size_of::<(f64, f64, f32)>();
        let small = cost_of(ShapeKind::Ink { strokes: Vec::new() });
        for (name, kind, bytes) in [
            ("table", table(LONG), LONG),
            ("group", group, LONG),
            ("opaque", opaque, LONG),
            ("ink", ShapeKind::Ink { strokes }, points),
            ("raw", chart(|chart| chart.raw = Some("x".repeat(LONG))), LONG),
            (
                "label",
                chart(|chart| chart.categories = vec!["x".repeat(LONG)]),
                LONG,
            ),
            (
                "part",
                chart(|chart| {
                    chart.kept = ChartKept {
                        parts: vec![part()],
                        ..ChartKept::default()
                    }
                }),
                LONG,
            ),
            (
                "values",
                series(|series| series.values = vec![None; LONG]),
                numbers,
            ),
            ("x", series(|series| series.x_values = vec![None; LONG]), numbers),
            ("sizes", series(|series| series.sizes = vec![None; LONG]), numbers),
            (
                "fills",
                series(|series| series.point_fills = vec![(0, Fill::None); 100]),
                fills,
            ),
        ] {
            let cost = cost_of(kind) - small;
            assert!(
                (bytes..3 * bytes + 8000).contains(&cost),
                "{name}: {cost} for {bytes}"
            );
        }
    }

    #[test]
    fn a_slide_both_decks_share_weighs_next_to_nothing() {
        let shape = Shape {
            kind: table(LONG),
            ..Shape::default()
        };
        let slide = Slide {
            shapes: vec![shape],
            ..Slide::default()
        };
        let deck = Presentation {
            slides: vec![Arc::new(slide)],
            ..Presentation::default()
        };
        assert!(cost(&deck, &deck) < 1000);
    }

    #[test]
    fn groups_nested_without_end_are_left_uncounted() {
        let nested = |depth: usize| {
            let innermost = Shape {
                kind: table(LONG),
                ..Shape::default()
            };
            let shape = (0..depth).fold(innermost, |inside, _| Shape {
                kind: ShapeKind::Group {
                    children: vec![inside],
                    child: Xfrm::default(),
                },
                ..Shape::default()
            });
            shapes_cost(&[shape], 0)
        };
        assert!(nested(DEEPEST_GROUP) > nested(DEEPEST_GROUP + 1) + LONG / 2);
    }
}
