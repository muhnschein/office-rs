// SPDX-License-Identifier: LGPL-2.1-or-later
#![no_main]

use libfuzzer_sys::fuzz_target;
use office_core::tiles::Tile;
use office_core::Limits;
use office_engine::view_of;

fuzz_target!(|bytes: &[u8]| {
    let limits = Limits::for_memory(0);
    for name in ["a.docx", "a.xlsx", "a.pptx"] {
        if let Ok(view) = view_of(name, bytes, limits) {
            let page = view.first_page();
            let (width, height) = view.page_size(page);
            view.columns(page, width / 2.0, width / 2.0 + 1000.0);
            view.rows(page, height / 2.0, height / 2.0 + 1000.0);
            view.place(page, (width / 2.0, height / 2.0), (9.0, 9.0));
            view.spot(page, width / 2.0, height / 2.0);
            view.styles();
            view.paint(page, 1.0, Tile { column: 0, row: 0 });
            view.paint(page, 2.0, Tile { column: 1, row: 1 });
        }
    }
});
