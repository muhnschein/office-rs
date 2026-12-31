// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
use office_core::numbers::pixels;
use office_core::tiles::{Tile, TILE};
use office_core::Limits;
use office_engine::view_of;
use std::ops::Range;

const LINE: [u8; 4] = [0xC0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

struct Picture {
    pixels: Vec<Vec<[u8; 4]>>,
}

impl Picture {
    fn of_slide(page: usize) -> Self {
        let bytes = include_bytes!("../../../tests/documents/charts.pptx");
        let view = view_of("charts.pptx", bytes, Limits::for_memory(0)).unwrap();
        let (width, height) = view.page_size(page);
        let zoom = 800.0 / width;
        let (width, height) = (800_u32, pixels(height * zoom));
        let tiles: Vec<Vec<_>> = (0..height.div_ceil(TILE))
            .map(|row| {
                (0..width.div_ceil(TILE))
                    .map(|column| view.paint(page, zoom, Tile { column, row }))
                    .collect()
            })
            .collect();
        let pixel = |x: u32, y: u32| {
            let tile = &tiles[(y / TILE) as usize][(x / TILE) as usize];
            tile.pixel(x % TILE, y % TILE).unwrap()
        };
        Self {
            pixels: (0..height)
                .map(|y| (0..width).map(|x| pixel(x, y)).collect())
                .collect(),
        }
    }

    fn count(&self, x: Range<usize>, y: Range<usize>, wanted: impl Fn([u8; 4]) -> bool) -> usize {
        self.pixels[y]
            .iter()
            .map(|row| row[x.clone()].iter().filter(|p| wanted(**p)).count())
            .sum()
    }

    fn clear_lanes(&self, top: usize, reach: usize) -> usize {
        let clear = |x: usize| (0..reach).all(|down| self.pixels[top + down][x - down] == WHITE);
        let lanes: Vec<bool> = (reach..800).map(clear).collect();
        lanes.windows(2).filter(|pair| pair[0] && !pair[1]).count()
    }
}

fn dark(pixel: [u8; 4]) -> bool {
    pixel[0] < 0x90
}

#[test]
fn both_halves_of_a_pie_carry_their_share_in_percent() {
    let pie = Picture::of_slide(0);
    for half in [230..320, 480..580] {
        let wide = |x: &usize| pie.count(*x..x + 1, 200..255, |p| p == WHITE) > 0;
        let letters = half.clone().filter(wide).count();
        assert!((35..80).contains(&letters), "{half:?}: {letters}");
    }
}

#[test]
fn a_thin_ring_carries_its_labels() {
    let ring = Picture::of_slide(6);
    let left = ring.count(20..400, 215..235, |p| p == [0x7A, 0x1F, 0x1F, 255]);
    let whole = ring.count(20..400, 180..200, |p| p == [0x7A, 0x1F, 0x1F, 255]);
    assert!(left > 400 && left + 60 < whole, "{left} of {whole}");
}

#[test]
fn a_scatter_chart_joins_its_points_with_a_line() {
    let run = Picture::of_slide(1);
    assert!(run.count(300..500, 100..320, |p| p == LINE) > 800);
}

#[test]
fn the_second_axis_shows_its_title_reading_upwards() {
    let meals = Picture::of_slide(2);
    let inked = |x: usize, y: usize| meals.pixels[y][x] != WHITE;
    let rows: Vec<usize> = (0..400).filter(|y| (740..800).any(|x| inked(x, *y))).collect();
    let (top, bottom) = (rows[0], rows[rows.len() - 1]);
    assert!((120..260).contains(&(bottom - top)), "{top} to {bottom}");
    let tallest = (740..800).find(|x| rows.iter().any(|y| inked(*x, *y))).unwrap();
    let first_letter = rows.iter().find(|y| inked(tallest, **y)).unwrap();
    assert!(bottom - first_letter < 20, "{first_letter} of {top} to {bottom}");
}

#[test]
fn long_names_beside_bars_stay_inside_the_slide() {
    let sold = Picture::of_slide(3);
    assert_eq!(sold.count(0..4, 0..450, |p| p != WHITE), 0);
    assert!(sold.count(30..300, 320..355, dark) > 200);
}

#[test]
fn names_under_columns_leave_room_between_each_other() {
    let guests = Picture::of_slide(4);
    let lanes = guests.clear_lanes(296, 40);
    assert!(lanes >= 11, "{lanes}");
}

#[test]
fn the_first_name_under_a_column_is_as_whole_as_the_next() {
    let guests = Picture::of_slide(4);
    let foot = |x: Range<usize>| (300..450).rfind(|y| guests.count(x.clone(), *y..y + 1, dark) > 0);
    assert_eq!(foot(0..30), foot(0..100));
    assert_eq!(foot(0..30), foot(30..90));
}

#[test]
fn a_point_far_outside_a_scatter_chart_leaves_the_rest_drawn() {
    let far = Picture::of_slide(5);
    assert!(far.count(100..400, 200..380, |p| p == LINE) > 800);
    assert_eq!(far.count(0..50, 0..450, |p| p != WHITE && p[0] > p[1]), 0);
}

#[test]
fn error_bars_of_points_beside_the_plot_stay_away() {
    let beside = Picture::of_slide(7);
    let marks = |x: Range<usize>| beside.count(x, 35..65, |p| p != WHITE);
    assert!(marks(380..460) >= 30);
    assert_eq!((marks(0..55), marks(775..800)), (0, 0));
}

#[test]
fn a_hidden_axis_leaves_its_names_out_and_its_room_to_the_columns() {
    let sold = Picture::of_slide(8);
    let column = |p| p == [0xF2, 0xB1, 0x34, 255];
    assert!(sold.count(0..800, 410..418, column) > 1000);
    assert_eq!(sold.count(60..800, 424..450, dark), 0);
}

#[test]
fn a_long_scatter_line_keeps_a_peak_to_the_side() {
    let depth = Picture::of_slide(9);
    assert!(depth.count(600..760, 0..450, |p| p[0] > 0xB0 && p[1] < 0x60) > 100);
}
