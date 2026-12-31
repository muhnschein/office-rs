// SPDX-License-Identifier: LGPL-2.1-or-later
use super::fills::{Bar, Texture};
use super::icons::Icon;
use gridcraft_engine::cf::{CfCache, CfLook};
use gridcraft_engine::core::{CellRef, Value};
use gridcraft_engine::model::{Color, Font, PatternType, Sheet, Style, Underline, Workbook};

pub struct Look {
    pub style: Style,
    pub fill: Option<[u8; 3]>,
    pub texture: Option<Texture>,
    pub bar: Option<Bar>,
    pub icon: Option<Icon>,
    pub hide_value: bool,
}

impl Look {
    pub fn of(book: &Workbook, index: usize, sheet: &Sheet, at: CellRef, cache: &mut CfCache) -> Self {
        let mut style = match sheet.table_at(at) {
            Some(table) => {
                let edges = cache.table_edges(sheet, table);
                gridcraft_engine::tables::table_cell_shown_style(book, index, table, edges, at)
            }
            None => book.styles.get(sheet.style_id(at)).clone(),
        };
        let conditional = cache.look(book, index, at).unwrap_or_default();
        if let Some(extra) = &conditional.style {
            overlay(&mut style, extra);
        }
        let texture = Texture::of(&style.fill, &book.theme).filter(|_| conditional.scale_fill.is_none());
        Self {
            fill: conditional
                .scale_fill
                .or_else(|| super::fills::colour(&style.fill, &book.theme)),
            texture,
            bar: Bar::of(&conditional),
            hide_value: conditional.hide_value || hidden_zero(sheet, at),
            icon: icon(conditional),
            style,
        }
    }
}

fn icon(conditional: CfLook) -> Option<Icon> {
    conditional.icon.map(|(set, index)| Icon { set, index })
}

fn hidden_zero(sheet: &Sheet, at: CellRef) -> bool {
    !sheet.show_zeros && matches!(sheet.value_ref(at), Some(Value::Number(number)) if *number == 0.0)
}

fn overlay(style: &mut Style, extra: &Style) {
    if extra.fill.pattern != PatternType::None {
        style.fill = extra.fill;
    }
    if extra.num_fmt.as_str() != "General" {
        style.num_fmt = extra.num_fmt.clone();
    }
    overlay_font(&mut style.font, extra);
    let (own, stated) = (&mut style.borders, &extra.borders);
    for (line, stated) in [
        (&mut own.left, stated.left),
        (&mut own.right, stated.right),
        (&mut own.top, stated.top),
        (&mut own.bottom, stated.bottom),
    ] {
        if !stated.is_none() {
            *line = stated;
        }
    }
}

fn overlay_font(font: &mut Font, extra: &Style) {
    let (stated, off) = (&extra.font, &extra.dxf_stated);
    if stated.color != Color::Auto {
        font.color = stated.color;
    }
    font.bold = (font.bold || stated.bold) && !off.bold;
    font.italic = (font.italic || stated.italic) && !off.italic;
    font.strike = (font.strike || stated.strike) && !off.strike;
    if stated.underline != Underline::None || off.underline {
        font.underline = stated.underline;
    }
}
