// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::search::{Hit, Search};
use crate::text::words::Words;
use crate::text::{Target, TextView};
use wordcraft_engine::doc::para::{InlineObject, OBJ};
use wordcraft_engine::doc::{Pos, StoryRef};

const DEEPEST_BOX: usize = 8;

impl TextView {
    pub(crate) fn search(&self, search: &mut Search) {
        let mut notes = Vec::new();
        self.search_story(StoryRef::Body, 0, search, &mut notes);
        for at in notes {
            stop::point();
            if search.is_over() {
                return;
            }
            let Some(Target::Note { paragraphs, .. }) = self
                .document
                .para_at(&at)
                .and_then(|paragraph| self.note(paragraph, at.off))
            else {
                continue;
            };
            let end = Pos::new(at.story, at.path.clone(), at.off + OBJ.len_utf8());
            let areas = self.areas(0, &at, &end);
            if !areas.is_empty() {
                search.add_note(0, &areas, paragraphs);
            }
        }
    }

    fn search_story(&self, story: StoryRef, depth: usize, search: &mut Search, notes: &mut Vec<Pos>) {
        for path in self.document.para_paths(story) {
            stop::point();
            if search.is_over() {
                return;
            }
            let Some(paragraph) = self.document.para(story, &path) else {
                continue;
            };
            let words = Words::of(&self.document, paragraph);
            let at = |off: usize| Pos::new(story, path.clone(), off);
            for found in search.ranges(&words.letters()) {
                let areas = self.areas(0, &at(found.start), &at(found.end));
                if !areas.is_empty() {
                    search.add(Hit {
                        page: 0,
                        areas,
                        in_note: None,
                    });
                }
            }
            for (off, object) in words.shown_objects() {
                if matches!(object, InlineObject::NoteRef { .. }) {
                    notes.push(at(off));
                } else if depth < DEEPEST_BOX {
                    for part in boxes(object) {
                        self.search_story(StoryRef::Part(part), depth + 1, search, notes);
                    }
                }
            }
        }
    }
}

fn boxes(object: &InlineObject) -> Vec<u32> {
    match object {
        InlineObject::Shape { story, .. } => story.iter().copied().collect(),
        InlineObject::Group { children, .. } => children.iter().flat_map(|child| boxes(&child.obj)).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
