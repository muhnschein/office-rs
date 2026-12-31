// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use crate::tiles::{Gap, TILE};

const MARGIN: f64 = TILE as f64;

fn sight(zoom: f64, x: f64, y: f64) -> Sight {
    Sight {
        page: (500.0, 5000.0),
        zoom,
        window: Area::new(x, y, 1000.0, 1000.0),
        gap: Gap::default(),
    }
}

fn wrapped_at(width: f64, y: f64) -> Sight {
    Sight {
        page: (width, 5000.0),
        ..sight(2.0, 0.0, y)
    }
}

fn paint(layers: &mut Layers<&'static str>, name: &'static str) {
    let wanted = layers.wanted(0.0);
    assert_ne!(wanted.len(), 0);
    for tile in layers.missing(&wanted) {
        assert!(layers.put(tile, layers.stamp(), name));
    }
}

fn painted(zoom: f64) -> Layers<&'static str> {
    let mut layers = Layers::default();
    layers.show(1, 0, sight(zoom, 0.0, 0.0), false);
    paint(&mut layers, "first");
    layers
}

fn area(shown: &[Shown], layer: u32) -> f64 {
    let of_layer = shown.iter().filter(|shown| shown.layer == layer);
    of_layer
        .map(|shown| shown.piece.target.width * shown.piece.target.height)
        .sum()
}

fn whole(area: f64) -> bool {
    (area - 1000.0 * 1000.0).abs() < 1.0
}

#[test]
fn a_new_zoom_is_drawn_once_the_fingers_are_up() {
    assert!((zoom_to_draw(2.0, 2.1, false) - 2.1).abs() < 1e-9);
    assert!((zoom_to_draw(2.0, 1.9, false) - 1.9).abs() < 1e-9);
    assert!((zoom_to_draw(0.0, 2.0, true) - 2.0).abs() < 1e-9);
}

#[test]
fn a_pinch_is_drawn_anew_only_when_it_went_far() {
    for near in [1.4, 1.9, 2.0, 2.1, 3.2] {
        assert!((zoom_to_draw(2.0, near, true) - 2.0).abs() < 1e-9, "{near}");
    }
    assert!((zoom_to_draw(2.0, 3.3, true) - 3.3).abs() < 1e-9);
    assert!((zoom_to_draw(2.0, 1.0, true) - 0.7).abs() < 1e-9);
}

#[test]
fn the_page_stays_on_screen_while_the_scale_changes() {
    let mut layers = painted(2.0);
    let first = layers.number();
    layers.show(1, 0, sight(3.0, 200.0, 0.0), true);
    assert_eq!(layers.number(), first);
    let shown = layers.shown();
    assert!(whole(area(&shown, first)));
    assert!(shown.iter().all(|shown| shown.stretched));

    layers.show(1, 0, sight(3.0, 200.0, 0.0), false);
    let second = layers.number();
    assert_ne!(second, first);
    assert!(whole(area(&layers.shown(), first)));

    let tile = layers.wanted(0.0)[0];
    assert!(layers.put(tile, layers.stamp(), "second"));
    let shown = layers.shown();
    assert!(whole(area(&shown, first)));
    let last = shown.last().unwrap();
    assert_eq!(
        (last.layer, last.piece.tile, last.stretched),
        (second, tile, false)
    );
}

#[test]
fn old_tiles_leave_when_new_ones_cover_the_window() {
    let mut layers = painted(2.0);
    let first = layers.number();
    layers.show(1, 0, sight(3.0, 0.0, 0.0), false);
    layers.drop_covered(|_| true);
    assert!(area(&layers.shown(), first) > 0.0);
    paint(&mut layers, "second");
    layers.drop_covered(|_| false);
    assert!(area(&layers.shown(), first) > 0.0);
    layers.drop_covered(|picture| *picture == "second");
    assert!(area(&layers.shown(), first).abs() < 1e-9);
    assert!(whole(area(&layers.shown(), layers.number())));
    assert!(layers.held().iter().all(|(layer, _)| *layer == layers.number()));
}

#[test]
fn tiles_beside_the_window_are_not_waited_for() {
    let mut layers = painted(2.0);
    layers.show(1, 0, sight(3.0, 0.0, 0.0), false);
    paint(&mut layers, "second");
    assert_ne!(layers.missing(&layers.wanted(MARGIN)).len(), 0);
    layers.drop_covered(|_| true);
    assert!(layers.shown().iter().all(|shown| shown.layer == layers.number()));
}

#[test]
fn a_late_tile_of_the_last_zoom_is_refused() {
    let mut layers = painted(2.0);
    let late = layers.stamp();
    layers.show(1, 0, sight(3.0, 0.0, 0.0), false);
    let tile = layers.wanted(0.0)[0];
    assert!(!layers.put(tile, late, "late"));
    assert_eq!(layers.get_mut(tile), None);
}

#[test]
fn an_edit_replaces_tiles_one_by_one() {
    let mut layers = painted(2.0);
    let first = layers.number();
    layers.show(2, 0, sight(2.0, 0.0, 0.0), false);
    assert_eq!(layers.number(), first);
    let wanted = layers.wanted(0.0);
    assert_eq!(layers.missing(&wanted), wanted);
    assert!(whole(area(&layers.shown(), first)));
    layers.put(wanted[0], layers.stamp(), "second");
    assert_eq!(layers.get_mut(wanted[0]), Some(&mut "second"));
    assert_eq!(layers.get_mut(wanted[1]), Some(&mut "first"));
}

#[test]
fn text_wrapped_anew_appears_all_at_once() {
    let mut layers = Layers::default();
    layers.show(1, 0, wrapped_at(500.0, 100.0), false);
    paint(&mut layers, "first");
    let first = layers.number();
    let before = layers.shown();
    assert_eq!(layers.whole(), Some(1));
    layers.show(2, 0, wrapped_at(400.0, 700.0), false);
    assert_eq!(layers.shown(), before);
    assert_eq!(layers.whole(), None);

    let tile = layers.wanted(0.0)[0];
    layers.put(tile, layers.stamp(), "second");
    layers.drop_covered(|_| true);
    assert_eq!(layers.shown(), before);

    layers.show(2, 0, wrapped_at(400.0, 710.0), false);
    let moved = layers.shown();
    assert!(moved.iter().all(|shown| shown.layer == first));
    let lowest = |shown: &[Shown]| shown.iter().map(|s| s.piece.target.bottom()).fold(0.0, f64::max);
    assert_eq!(
        (lowest(&before), lowest(&moved)),
        (1000.0, 990.0 + 24.0 - 10.0 - 4.0)
    );

    paint(&mut layers, "second");
    layers.drop_covered(|_| true);
    assert!(layers.shown().iter().all(|shown| shown.layer == layers.number()));
    assert_eq!(layers.whole(), Some(2));
    layers.show(3, 0, wrapped_at(400.0, 710.0), false);
    assert_eq!(layers.whole(), Some(3));
}

#[test]
fn text_wrapped_twice_holds_still_where_it_was_last_seen() {
    let mut layers = Layers::default();
    layers.show(1, 0, wrapped_at(500.0, 100.0), false);
    paint(&mut layers, "first");
    layers.show(2, 0, wrapped_at(400.0, 700.0), false);
    layers.show(2, 0, wrapped_at(400.0, 720.0), false);
    let before = layers.shown();
    layers.show(3, 0, wrapped_at(300.0, 1500.0), false);
    assert_eq!(layers.shown(), before);
    layers.show(3, 0, wrapped_at(300.0, 1520.0), false);
    assert!((layers.shown()[0].piece.source.y - (before[0].piece.source.y + 20.0)).abs() < 1e-9);
}

#[test]
fn a_still_picture_grows_with_the_fingers() {
    let gap = Gap {
        at: 8200.0,
        height: 150.0,
    };
    let mut layers = Layers::default();
    layers.show(
        1,
        0,
        Sight {
            gap,
            ..wrapped_at(500.0, 8000.0)
        },
        false,
    );
    paint(&mut layers, "first");
    layers.show(2, 0, wrapped_at(400.0, 9000.0), true);
    let before = layers.shown();
    let around = |y: f64| (y + 500.0) * 1.1 - 500.0;
    let mut now = wrapped_at(400.0, around(9000.0));
    now.zoom = 2.2;
    now.window.x = 50.0;
    layers.show(2, 0, now, true);
    let after = layers.shown();
    let bottom = |shown: &[Shown]| shown.iter().map(|s| s.piece.target.bottom()).fold(0.0, f64::max);
    let cut = |shown: &[Shown]| {
        let ends = shown.iter().map(|s| s.piece.target.bottom());
        ends.filter(|end| *end < 320.0).fold(0.0, f64::max)
    };
    assert_eq!((cut(&before), bottom(&before)), (200.0, 1000.0));
    assert!(
        (cut(&after) - (500.0 - 300.0 * 1.1)).abs() < 1e-6,
        "{}",
        cut(&after)
    );
    assert!((bottom(&after) - 1000.0).abs() < 1e-6);
    let ratio = |s: &Shown| s.piece.target.width / s.piece.source.width;
    assert!(after.iter().all(|s| s.stretched && (ratio(s) - 1.1).abs() < 1e-9));
}

#[test]
fn a_still_picture_follows_sideways_from_where_it_was_left() {
    let mut old = wrapped_at(500.0, 8000.0);
    old.window.x = 30.0;
    let mut now = wrapped_at(400.0, 9000.0);
    now.window.x = 100.0;
    let still = Still {
        sight: old,
        from: (now.window.x, now.window.y),
        zoom: now.zoom,
    };
    assert!((still.sight(&now).window.x - 30.0).abs() < 1e-9);
    now.zoom *= 1.5;
    now.window.x = 200.0;
    assert!((still.sight(&now).window.x - (30.0 * 1.5 + (200.0 - 100.0 * 1.5))).abs() < 1e-9);
}

#[test]
fn half_drawn_text_never_covers_the_still_picture() {
    let zoomed_far = Sight {
        zoom: 4.0,
        ..wrapped_at(400.0, 700.0)
    };
    for (revision, next) in [(3, wrapped_at(300.0, 900.0)), (2, zoomed_far)] {
        let mut layers = Layers::default();
        layers.show(1, 0, wrapped_at(500.0, 100.0), false);
        paint(&mut layers, "first");
        let first = layers.number();
        layers.show(2, 0, wrapped_at(400.0, 700.0), false);
        layers.put(layers.wanted(0.0)[0], layers.stamp(), "half");
        layers.show(revision, 0, next, true);
        assert!(layers.shown().iter().all(|shown| shown.layer == first));
        assert!(layers.held().iter().all(|(layer, _)| *layer == first));
    }
}

#[test]
fn a_late_tile_of_the_text_before_wrapping_is_refused() {
    let mut layers = Layers::default();
    layers.show(3, 0, wrapped_at(500.0, 0.0), false);
    paint(&mut layers, "first");
    let late = layers.stamp();
    layers.show(4, 0, wrapped_at(400.0, 0.0), false);
    let tile = layers.wanted(0.0)[0];
    assert!(!layers.put(tile, late, "late"));
    assert!(layers.put(tile, layers.stamp(), "second"));
}

#[test]
fn a_still_picture_leaves_when_scrolled_far() {
    for (x, y, stays) in [(499.0, 499.0, true), (500.0, 0.0, false), (0.0, -500.0, false)] {
        let mut layers = Layers::default();
        layers.show(1, 0, wrapped_at(500.0, 1000.0), false);
        paint(&mut layers, "first");
        let first = layers.number();
        layers.show(2, 0, wrapped_at(400.0, 1000.0), false);
        let mut now = wrapped_at(400.0, 1000.0 + y);
        now.window.x = x;
        layers.show(2, 0, now, false);
        assert_eq!(
            layers.held().iter().any(|(layer, _)| *layer == first),
            stays,
            "{x} {y}"
        );
    }
}

#[test]
fn old_layers_keep_only_what_is_in_sight() {
    let mut layers = Layers::default();
    layers.show(1, 0, sight(2.0, 0.0, 0.0), false);
    for tile in layers.wanted(MARGIN) {
        layers.put(tile, layers.stamp(), "first");
    }
    let first = layers.number();
    let count = |layers: &Layers<&str>| layers.held().iter().filter(|(layer, _)| *layer == first).count();
    assert_eq!(count(&layers), 6);
    layers.show(1, 0, sight(4.0, 0.0, 0.0), false);
    assert_eq!(count(&layers), 1);
}

#[test]
fn few_old_layers_are_kept() {
    let mut layers = painted(2.0);
    let first = layers.number();
    for zoom in [2.1, 2.2, 2.3] {
        layers.show(1, 0, sight(zoom, 0.0, 0.0), false);
        let tile = layers.wanted(0.0)[0];
        layers.put(tile, layers.stamp(), "next");
    }
    assert!(area(&layers.shown(), first) > 0.0);
    layers.show(1, 0, sight(2.4, 0.0, 0.0), false);
    let mut held: Vec<u32> = layers.held().into_iter().map(|(layer, _)| layer).collect();
    held.dedup();
    assert_eq!(held, [first, first + 2, first + 3]);
    assert!(whole(area(&layers.shown(), first)));
}

#[test]
fn a_layer_without_tiles_pushes_nothing_out() {
    let mut layers = painted(2.0);
    let first = layers.number();
    for zoom in [2.1, 2.2, 2.3, 2.4, 2.5, 2.6] {
        layers.show(1, 0, sight(zoom, 0.0, 0.0), false);
    }
    assert!(whole(area(&layers.shown(), first)));
}

#[test]
fn another_page_starts_empty() {
    let mut layers = painted(2.0);
    layers.show(1, 0, sight(3.0, 0.0, 0.0), false);
    let last = layers.number();
    layers.show(1, 1, sight(3.0, 0.0, 0.0), false);
    assert_eq!((layers.shown(), layers.held()), (vec![], vec![]));
    assert_eq!(layers.stamp().page, 1);
    assert_ne!(layers.number(), last);
}

#[test]
fn tiles_out_of_reach_are_dropped_from_the_front() {
    let mut layers = painted(2.0);
    let kept = layers.wanted(0.0)[0];
    layers.keep(&[kept]);
    assert_eq!(layers.held(), [(layers.number(), kept)]);
}

#[test]
fn a_view_that_moves_only_down_looks_ahead_only_there() {
    let mut layers: Layers<&str> = Layers::default();
    layers.show(1, 0, sight(4.0, 1024.0, 1024.0), false);
    let (columns, rows): (Vec<u32>, Vec<u32>) = layers
        .wanted_around(0.0, MARGIN)
        .iter()
        .map(|tile| (tile.column, tile.row))
        .unzip();
    assert_eq!((columns.iter().min(), columns.iter().max()), (Some(&2), Some(&3)));
    assert_eq!((rows.iter().min(), rows.iter().max()), (Some(&1), Some(&4)));
}

#[test]
fn a_view_is_filled_once_every_tile_in_sight_is_new_and_ready() {
    let mut layers = painted(2.0);
    assert!(layers.is_filled(|name| *name == "first"));
    assert!(!layers.is_filled(|name| *name == "second"));
    layers.show(2, 0, sight(2.0, 0.0, 0.0), false);
    assert!(!layers.is_filled(|_| true));
    let missing = layers.missing(&layers.wanted(0.0));
    let (last, others) = missing.split_last().unwrap();
    for tile in others {
        layers.put(*tile, layers.stamp(), "second");
    }
    assert!(!layers.is_filled(|_| true));
    layers.put(*last, layers.stamp(), "second");
    assert!(layers.is_filled(|_| true));
    layers.show(2, 0, sight(3.0, 0.0, 0.0), false);
    assert!(!layers.is_filled(|_| true));
}

#[test]
fn a_viewer_that_moves_on_to_a_page_changed_less_recently_takes_its_tiles() {
    let mut layers = Layers::default();
    layers.show(5, 0, sight(2.0, 0.0, 0.0), false);
    paint(&mut layers, "changed page");
    layers.show(1, 6, sight(2.0, 0.0, 0.0), false);
    let tile = layers.wanted(0.0)[0];
    assert!(layers.put(tile, layers.stamp(), "older page"));
}

#[test]
fn a_viewer_that_was_out_of_sight_takes_the_tiles_of_the_first_page() {
    let mut layers = Layers::default();
    layers.show(5, 4, sight(2.0, 0.0, 0.0), false);
    paint(&mut layers, "changed page");
    layers.clear();
    layers.show(1, 0, sight(2.0, 0.0, 0.0), false);
    let tile = layers.wanted(0.0)[0];
    assert!(layers.put(tile, layers.stamp(), "first page"));
}
