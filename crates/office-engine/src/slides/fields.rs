// SPDX-License-Identifier: LGPL-2.1-or-later
use super::frame::Place;
use deckcraft_engine::model::resolve::{self, Ctx};
use deckcraft_engine::model::text::{Paragraph, RunKind, TextBody};
use deckcraft_engine::model::{Presentation, Shape};
use deckcraft_text::datetime::{field_text, is_date_field, DateTime};
use deckcraft_text::Fields;

pub struct PageFields {
    number: String,
    footer: String,
    now: Option<DateTime>,
}

struct Field {
    start: usize,
    stored: usize,
    drawn: usize,
}

pub struct DrawnFields(Vec<Vec<Field>>);

impl PageFields {
    pub fn of(deck: &Presentation, page: usize) -> Self {
        Self {
            number: deck.slide_number(page).to_string(),
            footer: deck.header_footer.footer_text.clone(),
            now: DateTime::now_local(),
        }
    }
}

impl Fields for PageFields {
    fn field(&self, kind: &str) -> Option<String> {
        self.field_in(kind, None)
    }

    fn field_in(&self, kind: &str, language: Option<&str>) -> Option<String> {
        match kind {
            "slidenum" => Some(self.number.clone()),
            "footer" => Some(self.footer.clone()),
            _ if is_date_field(kind) => field_text(kind, language, self.now?),
            _ => None,
        }
    }
}

impl DrawnFields {
    pub fn of(ctx: &Ctx, shape: &Shape, body: &TextBody, fields: &dyn Fields) -> Self {
        let paragraph = |paragraph: &Paragraph| {
            let mut start = 0;
            let mut found = Vec::new();
            for run in &paragraph.runs {
                let stored = run.char_len();
                if let RunKind::Field { field } = &run.kind {
                    let language = resolve::run(ctx, shape, paragraph, &run.props).lang;
                    let drawn = fields.field_in(field, language.as_deref());
                    let drawn = drawn.map_or(stored, |text| text.chars().count());
                    found.push(Field { start, stored, drawn });
                }
                start = start.saturating_add(stored);
            }
            found
        };
        Self(body.paragraphs.iter().map(paragraph).collect())
    }

    pub fn drawn(&self, (para, at): Place) -> Place {
        let mut drawn = at;
        for field in self.0.get(para).into_iter().flatten() {
            let Some(inside) = at.checked_sub(field.start) else {
                break;
            };
            let behind = drawn.saturating_add(field.drawn);
            drawn = if inside >= field.stored {
                behind.saturating_sub(field.stored)
            } else {
                drawn.min(behind.saturating_sub(inside))
            };
        }
        (para, drawn)
    }

    pub fn stored(&self, (para, at): Place) -> Place {
        let mut at = at;
        for field in self.0.get(para).into_iter().flatten() {
            let Some(inside) = at.checked_sub(field.start) else {
                break;
            };
            let end = field.start.saturating_add(field.stored);
            if inside < field.drawn {
                let nearer_end = inside >= field.drawn.div_ceil(2);
                return (para, if nearer_end { end } else { field.start });
            }
            at = end.saturating_add(inside.saturating_sub(field.drawn));
        }
        (para, at)
    }
}

#[cfg(test)]
mod tests {
    use super::{DrawnFields, Field, PageFields};
    use deckcraft_engine::model::{Presentation, Slide};
    use deckcraft_text::Fields;
    use std::sync::Arc;

    fn field(start: usize, stored: usize, drawn: usize) -> Field {
        Field { start, stored, drawn }
    }

    #[test]
    fn places_beside_fields_survive_the_way_to_the_drawing_and_back() {
        let fields = DrawnFields(vec![vec![field(2, 3, 1), field(6, 1, 4)]]);
        for place in [0, 1, 2, 5, 6, 7, 8] {
            assert_eq!(fields.stored(fields.drawn((0, place))), (0, place));
        }
        let drawn = [2, 5, 6, 7, 8].map(|at| fields.drawn((0, at)).1);
        assert_eq!(drawn, [2, 3, 4, 8, 9]);
        assert_eq!(fields.drawn((0, 4)), (0, 3));
        assert_eq!(fields.drawn((1, 4)), (1, 4));
    }

    #[test]
    fn a_place_inside_a_field_goes_to_its_nearer_end() {
        let fields = DrawnFields(vec![vec![field(2, 1, 4)]]);
        assert_eq!([3, 4, 5, 6].map(|at| fields.stored((0, at)).1), [2, 3, 3, 3]);
    }

    #[test]
    fn a_page_knows_its_number_its_footer_and_the_day() {
        let mut deck = Presentation {
            slides: vec![Arc::new(Slide::default()), Arc::new(Slide::default())],
            ..Presentation::default()
        };
        deck.header_footer.footer_text = "Harbour".to_owned();
        let fields = PageFields::of(&deck, 1);
        assert_eq!(fields.field("slidenum").as_deref(), Some("2"));
        assert_eq!(fields.field("footer").as_deref(), Some("Harbour"));
        assert!(fields.field("datetime1").is_some_and(|day| day.contains("20")));
        assert_eq!(fields.field("season"), None);
    }
}
