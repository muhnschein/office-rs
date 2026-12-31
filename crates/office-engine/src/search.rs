// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::text::Piece;
use craft_text::find::{FindOptions, FindPattern};
use office_core::numbers::real;
use office_core::search::{Letters, Query, MOST_HITS};
use office_core::tiles::Area;
use std::ops::Range;

pub type NoteText = Vec<Vec<Piece>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub page: usize,
    pub areas: Vec<Area>,
    pub in_note: Option<InNote>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InNote {
    pub note: usize,
    pub paragraph: usize,
    pub letters: Range<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub hits: Vec<Hit>,
    pub notes: Vec<NoteText>,
    pub more: bool,
}

impl Hit {
    fn ends_after(&self, (x, y): (f64, f64)) -> bool {
        let is_after = |area: &Area| area.bottom() > y && (area.y > y || area.right() > x);
        self.in_note.is_some() || self.areas.iter().any(is_after)
    }
}

impl Found {
    #[must_use]
    pub fn first_from(&self, page: usize, at: (f64, f64)) -> usize {
        let is_after = |hit: &Hit| hit.page > page || hit.page == page && hit.ends_after(at);
        self.hits.iter().position(is_after).unwrap_or(0)
    }

    #[must_use]
    pub fn areas(&self, page: usize, within: &Area, but: usize) -> Vec<Area> {
        let current = self.hits.get(but).filter(|hit| hit.page == page);
        let current = current.map_or(&[][..], |hit| &hit.areas);
        let others = self.hits.iter().enumerate();
        let others = others.filter(|(at, hit)| *at != but && hit.page == page);
        let across = |area: &Area| area.right() > within.x && area.x < within.right();
        let down = |area: &Area| area.bottom() > within.y && area.y < within.bottom();
        let seen = |area: &&Area| across(area) && down(area) && !current.contains(area);
        let mut joined: Vec<Area> = Vec::new();
        for area in others.flat_map(|(_, hit)| &hit.areas).filter(seen) {
            match joined.last_mut() {
                Some(last) if is_beside(last, area) => last.width = area.right() - last.x,
                _ => joined.push(*area),
            }
        }
        joined
    }

    #[must_use]
    pub fn way_into_note(&self, hit: &Hit) -> Option<(usize, f64)> {
        let place = hit.in_note.as_ref()?;
        let pieces = self.notes.get(place.note)?.get(place.paragraph)?;
        let letters: usize = pieces.iter().map(|piece| piece.words.chars().count()).sum();
        let share = real(place.letters.start) / real(letters.max(1));
        Some((place.paragraph, share))
    }

    #[must_use]
    pub fn note_of(&self, at: usize) -> Option<(&NoteText, Vec<(&InNote, bool)>)> {
        let here = self.hits.get(at)?.in_note.as_ref()?;
        let same = self.hits.iter().enumerate().filter_map(|(other, hit)| {
            let found = hit.in_note.as_ref()?;
            (found.note == here.note).then_some((found, other == at))
        });
        Some((self.notes.get(here.note)?, same.collect()))
    }
}

fn is_beside(last: &Area, next: &Area) -> bool {
    let same_line = (last.y, last.height) == (next.y, next.height);
    same_line && next.x >= last.x && next.right() >= last.right() && next.x - last.right() < 0.01
}

pub(crate) struct Search {
    pattern: Option<FindPattern>,
    letters: usize,
    whole: bool,
    pub found: Found,
}

impl Search {
    pub fn of(query: &Query) -> Self {
        let word = Letters::of(&query.word);
        let options = FindOptions {
            match_case: query.match_case,
            whole_word: query.whole,
            literal: true,
            ..FindOptions::default()
        };
        let pattern = FindPattern::compile(word.text(), &options).ok();
        Self {
            pattern: pattern.filter(|_| !query.is_empty()),
            letters: word.len(),
            whole: query.whole,
            found: Found::default(),
        }
    }

    pub fn is_over(&self) -> bool {
        self.pattern.is_none() || self.found.more
    }

    pub fn ranges(&self, letters: &Letters) -> Vec<Range<usize>> {
        let left = (MOST_HITS + 1).saturating_sub(self.found.hits.len());
        let found = self
            .pattern
            .iter()
            .flat_map(|pattern| pattern.find_all(letters.text(), left));
        found.filter_map(|range| letters.origin(&range)).collect()
    }

    pub fn takes(&self, text: &str) -> bool {
        let letters = Letters::of(text);
        if self.whole && letters.len() != self.letters {
            return false;
        }
        let hits = self
            .pattern
            .iter()
            .flat_map(|pattern| pattern.find_all(letters.text(), 1));
        hits.count() > 0
    }

    pub fn add(&mut self, hit: Hit) {
        if self.found.hits.len() < MOST_HITS {
            self.found.hits.push(hit);
        } else {
            self.found.more = true;
        }
    }

    pub fn add_note(&mut self, page: usize, areas: &[Area], paragraphs: NoteText) {
        let note = self.found.notes.len();
        let before = self.found.hits.len();
        for (paragraph, pieces) in paragraphs.iter().enumerate() {
            let words: String = pieces.iter().map(|piece| piece.words.as_str()).collect();
            for letters in self.ranges(&Letters::of(&words)) {
                self.add(Hit {
                    page,
                    areas: areas.to_vec(),
                    in_note: Some(InNote {
                        note,
                        paragraph,
                        letters,
                    }),
                });
            }
        }
        if self.found.hits.len() > before {
            self.found.notes.push(paragraphs);
        }
    }
}

#[cfg(test)]
mod tests;
