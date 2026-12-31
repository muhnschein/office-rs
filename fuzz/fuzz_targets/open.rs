// SPDX-License-Identifier: LGPL-2.1-or-later
#![no_main]
mod parts;

use libfuzzer_sys::{fuzz_mutator, fuzz_target};
use office_core::tiles::Tile;
use office_core::{Format, Limits};
use office_engine::{resave, view_of, View};
use std::hint::black_box;

fn look_at(view: &View, page: usize) {
    let (width, height) = view.page_size(page);
    black_box(view.columns(page, width / 2.0, width / 2.0 + 1000.0));
    black_box(view.rows(page, height / 2.0, height / 2.0 + 1000.0));
    black_box(view.place(page, (width / 2.0, height / 2.0), (9.0, 9.0)));
    view.spot(page, width / 2.0, height / 2.0);
    black_box(view.styles());
    view.titles();
    for step in 0..8 {
        let place = (width / 2.0, height * f64::from(step) / 8.0);
        black_box(view.target(page, place, 12.0));
    }
    black_box(view.bookmark("_top"));
    black_box(view.paint(page, 1.0, Tile { column: 0, row: 0 }));
    black_box(view.paint(page, 2.0, Tile { column: 1, row: 1 }));
}

fuzz_mutator!(|data: &mut [u8], size: usize, max_size: usize, seed: u32| {
    parts::change(data, size, max_size, seed)
});

fuzz_target!(|bytes: &[u8]| {
    let limits = Limits::for_memory(0);
    for format in Format::ALL {
        if format == Format::Odt {
            resave("a.odt", bytes).ok();
        }
        let name = format!("a.{}", format.extension());
        if let Ok(view) = view_of(&name, bytes, limits) {
            for page in [view.first_page(), view.page_count().saturating_sub(1)] {
                look_at(&view, page);
            }
        }
    }
});
