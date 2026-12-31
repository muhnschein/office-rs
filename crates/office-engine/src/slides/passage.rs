// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::slides::frame::{Frame, Place, Stage, TextBox};
use crate::slides::shift::SlideSpot;
use crate::slides::step::OnSlide;
use crate::slides::worn::Worn;
use crate::text::{Align, Look, Writing};
use deckcraft_engine::model::edit::{props_at, text_range};
use deckcraft_engine::model::resolve::{self, Ctx};
use deckcraft_engine::model::text::{Align as Aligned, Bullet, Paragraph as Words, TextBody};
use deckcraft_engine::model::{Background, ColorRef, Fill, Presentation};
use deckcraft_engine::{DocState, TextSel};
use office_core::numbers::single;
use office_core::tiles::Area;
use office_core::typing::Paragraph;
use std::sync::Arc;

#[derive(Default)]
pub struct SlidePassage {
    writing: Writing,
    slide: OnSlide,
    caret: Option<(usize, TextBox, Place)>,
    marks: Vec<Area>,
    text: String,
}

impl SlidePassage {
    pub fn new(state: &DocState, held: bool, composed: usize, revision: u64) -> Self {
        let page = state.selection.slide;
        let Some(slide) = state.doc.slides.get(page) else {
            return Self::default();
        };
        let drawn = Stage::of(&state.doc, page).filter(|_| held);
        let edited = state.selection.text.as_ref();
        let mut passage = Self {
            slide: OnSlide {
                page,
                revision,
                held,
                hidden: slide.hidden,
                background: background(slide.background.as_ref(), drawn.as_ref().map(|drawn| &drawn.ctx)),
                background_kind: background_kind(slide.background.as_ref()),
                frame: None,
                blanks: drawn.as_ref().map_or_else(Vec::new, |drawn| {
                    drawn.blanks(edited.map(|selected| selected.shape))
                }),
            },
            ..Self::default()
        };
        if let (Some(drawn), Some(selected)) = (&drawn, edited) {
            passage.write(drawn, selected, page, composed);
        }
        passage
    }

    fn write(&mut self, stage: &Stage, selected: &TextSel, page: usize, composed: usize) {
        let text_box = text_box_of(selected);
        let Some(frame) = stage.frame(text_box) else {
            return;
        };
        let (start, end) = selected.ordered();
        let caret = selected.caret;
        let composed_from = (caret.0, caret.1.saturating_sub(composed));
        self.writing = Writing {
            paragraph: paragraph(&frame.body, selected),
            caret: frame.bar(caret),
            start: frame.bar(start),
            end: frame.bar(end),
            selecting: start != end,
            composed: frame.areas(composed_from, caret),
            look: look(&stage.ctx, &frame, start, end),
        };
        self.slide.frame = Some(frame.area);
        self.caret = Some((page, text_box, caret));
        if start != end {
            self.marks = frame.areas(start, end);
            self.text = text_range(&frame.body, start, end);
        }
    }

    pub fn wear(&mut self, worn: &[Worn]) {
        for worn in worn {
            worn.show_in(&mut self.writing.look);
        }
    }

    pub fn writing(&self) -> &Writing {
        &self.writing
    }

    pub fn slide(&self) -> &OnSlide {
        &self.slide
    }

    pub fn marks(&self) -> &[Area] {
        &self.marks
    }

    pub fn selected_text(&self) -> &str {
        &self.text
    }

    pub fn spot(&self, deck: &Arc<Presentation>, page: usize, at: (f64, f64)) -> SlideSpot {
        SlideSpot {
            page,
            at,
            caret: self.caret,
            seen: Arc::clone(deck),
        }
    }
}

pub fn text_box_of(selected: &TextSel) -> TextBox {
    TextBox {
        shape: selected.shape,
        cell: selected.cell,
    }
}

fn background(own: Option<&Background>, ctx: Option<&Ctx>) -> String {
    match (own, ctx) {
        (
            Some(Background::Fill {
                fill: Fill::Solid { color },
            }),
            Some(ctx),
        ) => web_color(ctx, color),
        _ => String::new(),
    }
}

fn background_kind(own: Option<&Background>) -> &'static str {
    let Some(Background::Fill { fill }) = own else {
        return "";
    };
    match fill {
        Fill::Solid { .. } => "color",
        Fill::Picture(_) => "picture",
        Fill::Gradient(_) => "gradient",
        Fill::Pattern(_) => "pattern",
        Fill::None | Fill::Group | Fill::Background => "",
    }
}

fn web_color(ctx: &Ctx, color: &ColorRef) -> String {
    let shown = ctx.color(color, None);
    format!("#{:02x}{:02x}{:02x}", shown.r, shown.g, shown.b)
}

fn paragraph(body: &TextBody, selected: &TextSel) -> Paragraph {
    let (start, end) = selected.ordered();
    let text = body.paragraphs.get(start.0).map_or_else(String::new, Words::text);
    if start.0 == end.0 {
        return Paragraph {
            text,
            caret: selected.caret.1,
            anchor: selected.anchor.1,
        };
    }
    let before: String = text.chars().take(start.1).collect();
    Paragraph {
        text: format!("{before}\n"),
        caret: start.1.saturating_add(1),
        anchor: start.1,
    }
}

fn first_letter(body: &TextBody, from: Place, to: Place) -> Place {
    let ends_here = |place: Place| {
        body.paragraphs
            .get(place.0)
            .is_some_and(|words| words.char_len() <= place.1)
    };
    let mut before = from;
    while before.0 < to.0 && ends_here(before) {
        before = (before.0.saturating_add(1), 0);
    }
    (before.0, before.1.saturating_add(1))
}

pub fn look(ctx: &Ctx, frame: &Frame, from: Place, to: Place) -> Look {
    let first = if from == to {
        from
    } else {
        first_letter(&frame.body, from, to)
    };
    let Some(paragraph) = frame.body.paragraphs.get(first.0) else {
        return Look::default();
    };
    let shown = resolve::run(ctx, &frame.shape, paragraph, &props_at(&frame.body, first));
    let color = resolve::text_color(ctx, &shown);
    let to_the_end = frame.body.paragraphs.iter().take(to.0.saturating_add(1));
    let props: Vec<_> = to_the_end
        .skip(from.0)
        .map(|paragraph| resolve::para(ctx, &frame.shape, paragraph))
        .collect();
    let align = props.first().map(|props| align(props.align));
    Look {
        bold: shown.bold == Some(true),
        italic: shown.italic == Some(true),
        underline: shown.underline.as_deref().is_some_and(|line| line != "none"),
        bullets: props
            .iter()
            .all(|props| matches!(props.bullet, Some(Bullet::Char { .. }))),
        color: format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b),
        size: single(shown.size.unwrap_or_default()),
        font: resolve::font_family(ctx, &shown),
        align: align.filter(|shared| props.iter().all(|props| self::align(props.align) == *shared)),
        highlight: shown
            .highlight
            .as_ref()
            .map_or_else(String::new, |color| web_color(ctx, color)),
        ..Look::default()
    }
}

fn align(align: Option<Aligned>) -> Align {
    match align {
        None | Some(Aligned::Left) => Align::Left,
        Some(Aligned::Center) => Align::Center,
        Some(Aligned::Right) => Align::Right,
        Some(_) => Align::Justify,
    }
}
