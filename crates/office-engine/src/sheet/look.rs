// SPDX-License-Identifier: LGPL-2.1-or-later
use gridcraft_engine::cf::CfCache;
use gridcraft_engine::core::CellRef;
use gridcraft_engine::model::{Color, PatternType, Sheet, Style, Workbook};

pub struct Look {
    pub style: Style,
    pub fill: Option<[u8; 3]>,
    pub bar: Option<(f32, [u8; 3])>,
    pub hide_value: bool,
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
