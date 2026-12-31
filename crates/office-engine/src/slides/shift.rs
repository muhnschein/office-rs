// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::slides::frame::{Place, Stage, TextBox};
use crate::text::moved_in_text;
use deckcraft_engine::model::{find_shape, Presentation, ShapeKind};
use std::fmt;
use std::sync::Arc;

#[derive(Clone)]
pub struct SlideSpot {
    pub(crate) page: usize,
    pub(crate) at: (f64, f64),
    pub(crate) caret: Option<(usize, TextBox, Place)>,
    pub(crate) seen: Arc<Presentation>,
}

impl PartialEq for SlideSpot {
    fn eq(&self, other: &Self) -> bool {
        (self.page, self.at, self.caret) == (other.page, other.at, other.caret)
            && Arc::ptr_eq(&self.seen, &other.seen)
    }
}

impl fmt::Debug for SlideSpot {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("SlideSpot")
            .field("page", &self.page)
            .field("at", &self.at)
            .field("caret", &self.caret)
            .finish_non_exhaustive()
    }
}

impl SlideSpot {
    #[must_use]
    pub fn page_now(&self, now: &Presentation) -> Option<usize> {
        let id = self.seen.slides.get(self.page)?.id;
        now.slides.iter().position(|slide| slide.id == id)
    }

    #[must_use]
    pub fn hit(&self, now: &Presentation) -> Option<(TextBox, Place)> {
        let (text_box, place) = Stage::of(&self.seen, self.page)?.hit(self.at)?;
        Some((text_box, self.moved(now, text_box, place)?))
    }

    #[must_use]
    pub fn near(&self, now: &Presentation, text_box: TextBox) -> Option<Place> {
        let frame = Stage::of(&self.seen, self.page)?.frame(text_box)?;
        self.moved(now, text_box, frame.place_at(self.at))
    }

    fn moved(&self, now: &Presentation, text_box: TextBox, place: Place) -> Option<Place> {
        let then = words(&self.seen, self.page, text_box)?;
        let now = words(now, self.page_now(now)?, text_box)?;
        let caret = self
            .caret
            .filter(|(page, held, _)| (*page, *held) == (self.page, text_box));
        let caret = caret.map(|(_, _, place)| offset(&then, place));
        Some(place_at(
            &now,
            moved_in_text(&then, &now, caret, offset(&then, place)),
        ))
    }
}

fn words(deck: &Presentation, page: usize, text_box: TextBox) -> Option<String> {
    let shape = find_shape(&deck.slides.get(page)?.shapes, text_box.shape)?;
    let text = match (&shape.kind, text_box.cell) {
        (ShapeKind::Table(table), Some((row, column))) => Some(&table.cell(row, column)?.text),
        _ => shape.text.as_ref(),
    };
    Some(text.map_or_else(String::new, |text| text.text()))
}

fn offset(text: &str, (para, ch): Place) -> usize {
    let before: usize = text.split('\n').take(para).map(|line| line.len() + 1).sum();
    let line = text
        .get(before..)
        .and_then(|rest| rest.split('\n').next())
        .unwrap_or("");
    before.min(text.len()) + line.char_indices().nth(ch).map_or(line.len(), |(at, _)| at)
}

fn place_at(text: &str, offset: usize) -> Place {
    let mut end = offset.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let before = &text[..end];
    let line = before.rsplit('\n').next().unwrap_or("");
    (before.matches('\n').count(), line.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_survives_the_way_through_plain_text() {
        let text = "Ägypten\n\nund 🙂 mehr";
        for place in [(0, 0), (0, 1), (0, 7), (1, 0), (2, 4), (2, 5), (2, 10)] {
            assert_eq!(place_at(text, offset(text, place)), place);
        }
        assert_eq!(place_at(text, offset(text, (0, 99))), (0, 7));
        assert_eq!(place_at(text, offset(text, (9, 9))), (2, 10));
        assert_eq!(place_at(text, 1), (0, 0));
    }
}
