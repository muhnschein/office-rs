// SPDX-License-Identifier: LGPL-2.1-or-later
use deckcraft_engine::model::chart::{Chart, Series};
use deckcraft_engine::model::table::Cell;
use deckcraft_engine::model::text::{Paragraph, Run, TextBody};
use deckcraft_engine::model::{Presentation, Shape, ShapeKind, Slide, Table};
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
    undo_cost(old, newer) + gone.map(|slide| slide_cost(slide)).sum::<usize>()
}

fn slide_cost(slide: &Slide) -> usize {
    size_of::<Slide>() + text_cost(&slide.notes) + shapes_cost(&slide.shapes, 0)
}

fn shapes_cost(shapes: &[Shape], depth: usize) -> usize {
    shapes.iter().map(|shape| shape_cost(shape, depth)).sum()
}

fn shape_cost(shape: &Shape, depth: usize) -> usize {
    let inside = match &shape.kind {
        ShapeKind::Group { children, .. } if depth < DEEPEST_GROUP => shapes_cost(children, depth + 1),
        ShapeKind::Table(table) => table_cost(table),
        ShapeKind::Chart(chart) => chart_cost(chart),
        ShapeKind::Ink { strokes } => size_of_val(strokes.as_slice()),
        ShapeKind::Opaque { xml, .. } => xml.len(),
        _ => 0,
    };
    size_of::<Shape>() + shape.text.as_ref().map_or(0, text_cost) + inside
}

fn table_cost(table: &Table) -> usize {
    let cells = table.rows.iter().flat_map(|row| &row.cells);
    cells.map(|cell| size_of::<Cell>() + text_cost(&cell.text)).sum()
}

fn chart_cost(chart: &Chart) -> usize {
    let parts = chart
        .kept
        .parts
        .iter()
        .map(|part| part.bytes.len())
        .sum::<usize>();
    let labels = chart
        .categories
        .iter()
        .map(|label| size_of::<String>() + label.len());
    let series = chart.series.iter().map(series_cost).sum::<usize>();
    size_of::<Chart>() + chart.raw.as_ref().map_or(0, String::len) + parts + labels.sum::<usize>() + series
}

fn series_cost(series: &Series) -> usize {
    let numbers = [&series.values, &series.x_values, &series.sizes];
    let numbers = numbers.iter().map(|numbers| size_of_val(numbers.as_slice()));
    size_of::<Series>() + numbers.sum::<usize>() + size_of_val(series.point_fills.as_slice())
}

fn text_cost(text: &TextBody) -> usize {
    let paragraphs = text.paragraphs.iter().map(paragraph_cost).sum::<usize>();
    size_of_val(text.list_style.levels.as_slice()) + paragraphs
}

fn paragraph_cost(paragraph: &Paragraph) -> usize {
    let runs = paragraph.runs.iter().map(|run| size_of::<Run>() + run.text.len());
    size_of::<Paragraph>() + runs.sum::<usize>()
}
