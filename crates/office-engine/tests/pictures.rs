// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
use deckcraft_engine::render::{forget_pictures, picture_bytes};
use office_core::tiles::Tile;
use office_core::Limits;
use office_engine::{view_of, View};
use std::sync::Barrier;
use std::thread;

const PHOTO: usize = 800 * 450 * 4;
const LARGE_PHOTO: usize = 9 * PHOTO;
const COLOURS: [[u8; 4]; 5] = [
    [200, 30, 30, 255],
    [30, 160, 60, 255],
    [40, 70, 200, 255],
    [230, 180, 20, 255],
    [120, 20, 140, 255],
];

fn photos(picture_bytes: usize) -> View {
    let limits = Limits {
        picture_bytes: picture_bytes as u64,
        ..Limits::for_memory(0)
    };
    let bytes = include_bytes!("../../../tests/documents/photos.pptx");
    view_of("photos.pptx", bytes, limits).unwrap()
}

fn colour(view: &View, page: usize, zoom: f64) -> [u8; 4] {
    let raster = view.paint(page, zoom, Tile { column: 0, row: 0 });
    let middle = (raster.height as usize / 4) * raster.width as usize + raster.width as usize / 4;
    raster.rgba[middle * 4..][..4].try_into().unwrap()
}

#[test]
fn pictures_in_text_are_let_go_when_the_document_closes() {
    let open = || {
        let bytes = include_bytes!("../../../tests/documents/pictures.docx");
        view_of("pictures.docx", bytes, Limits::for_memory(0)).unwrap()
    };
    let paint_all = |view: &View| {
        for row in 0..8 {
            drop(view.paint(0, 1.0, Tile { column: 0, row }));
        }
        wordcraft_render::picture_bytes()
    };
    let (first, second) = (open(), open());
    let both = paint_all(&first).max(paint_all(&second));
    drop(first);
    let one = wordcraft_render::picture_bytes();
    assert!(0 < one && one <= both, "{one} of {both}");
    drop(second);
    assert_eq!(wordcraft_render::picture_bytes(), 0);
}

#[test]
fn pictures_in_slides_take_no_more_memory_than_allowed() {
    let small = photos(2 * PHOTO);
    for (page, wanted) in COLOURS[..3].iter().enumerate() {
        assert_eq!(colour(&small, page, 1.0), *wanted, "page {page}");
        assert!((PHOTO..=2 * PHOTO).contains(&picture_bytes()));
    }
    assert_ne!(colour(&small, 3, 1.0), COLOURS[3]);
    assert_eq!(colour(&small, 4, 2.0), COLOURS[4]);
    assert!((PHOTO..=2 * PHOTO).contains(&picture_bytes()));
    drop(small);
    assert_eq!(picture_bytes(), 0);

    let roomy = photos(LARGE_PHOTO);
    assert_eq!(colour(&roomy, 3, 0.5), COLOURS[3]);
    assert_eq!(picture_bytes(), 512 * 288 * 4);
    drop(roomy);

    let shared = photos(4 * PHOTO);
    for _ in 0..8 {
        let start = Barrier::new(4);
        thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    start.wait();
                    colour(&shared, 0, 0.25)
                });
            }
        });
        assert_eq!(picture_bytes(), 256 * 144 * 4);
        forget_pictures();
    }
}
