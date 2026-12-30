// SPDX-License-Identifier: LGPL-2.1-or-later
use super::frame::Stage;
use super::SlidesView;
use crate::search::{Hit, Search};
use crate::text::Piece;

impl SlidesView {
    pub(crate) fn search(&self, search: &mut Search) {
        for page in 0..self.page_count() {
            stop::point();
            if search.is_over() {
                return;
            }
            let found = Stage::of(self.slides(), page)
                .map_or_else(Vec::new, |stage| stage.search(|letters| search.ranges(letters)));
            for areas in found {
                search.add(Hit {
                    page,
                    areas,
                    in_note: None,
                });
            }
            let whole = |words: String| vec![Piece { words, link: None }];
            search.add_note(page, &[], self.notes(page).into_iter().map(whole).collect());
        }
    }
}
