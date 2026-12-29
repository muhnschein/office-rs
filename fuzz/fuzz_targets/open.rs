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
            view.paint(view.first_page(), 1.0, Tile { column: 0, row: 0 });
        }
    }
});
