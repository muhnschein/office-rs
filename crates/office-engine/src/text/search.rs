// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::search::{Hit, Search};
use crate::text::words::Words;
use crate::text::TextView;
use wordcraft_engine::doc::para::{InlineObject, OBJ};
use wordcraft_engine::doc::{BoxBudget, Pos, StoryRef};

impl TextView {
    pub(crate) fn search(&self, search: &mut Search) {
        let mut notes = Vec::new();
        self.search_story(StoryRef::Body, &mut BoxBudget::default(), search, &mut notes);
        for (at, note) in notes {
            stop::point();
            if search.is_over() {
                return;
            }
            let end = Pos::new(at.story, at.path.clone(), at.off.saturating_add(OBJ.len_utf8()));
            let areas = self.areas(0, &at, &end);
            if !areas.is_empty() {
                search.add_note(0, &areas, self.note_text(note));
            }
        }
    }

    fn search_story(
        &self,
        story: StoryRef,
        open: &mut BoxBudget,
        search: &mut Search,
        notes: &mut Vec<(Pos, u32)>,
    ) {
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
                stop::point();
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
                if let InlineObject::NoteRef { id, .. } = object {
                    notes.push((at(off), *id));
                }
                for part in boxes(object) {
                    if open.enter(part) {
                        self.search_story(StoryRef::Part(part), open, search, notes);
                        open.leave();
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
