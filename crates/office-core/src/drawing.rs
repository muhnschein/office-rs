// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::tiles::Tile;
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stamp {
    pub revision: u64,
    pub page: usize,
    pub zoom: f64,
}

impl Stamp {
    pub(crate) fn same_place(&self, other: &Self) -> bool {
        let same_revision = Self {
            revision: other.revision,
            ..*self
        };
        same_revision == *other
    }
}

#[derive(Debug)]
pub struct TileStore<T> {
    stamp: Stamp,
    tiles: HashMap<Tile, (u64, T)>,
}

impl<T> Default for TileStore<T> {
    fn default() -> Self {
        Self {
            stamp: Stamp::default(),
            tiles: HashMap::new(),
        }
    }
}

impl<T> TileStore<T> {
    #[must_use]
    pub fn stamp(&self) -> Stamp {
        self.stamp
    }

    pub fn show(&mut self, stamp: Stamp) {
        if !self.stamp.same_place(&stamp) {
            self.tiles.clear();
        }
        self.stamp = stamp;
    }

    #[must_use]
    pub fn missing(&self, wanted: &[Tile]) -> Vec<Tile> {
        let current = |tile: &Tile| {
            self.tiles
                .get(tile)
                .is_some_and(|(revision, _)| *revision == self.stamp.revision)
        };
        wanted.iter().filter(|tile| !current(tile)).copied().collect()
    }

    pub fn put(&mut self, tile: Tile, stamp: Stamp, picture: T) -> bool {
        let newer = self
            .tiles
            .get(&tile)
            .is_none_or(|(revision, _)| *revision < stamp.revision);
        let fits = self.stamp.same_place(&stamp) && newer;
        if fits {
            self.tiles.insert(tile, (stamp.revision, picture));
        }
        fits
    }

    pub fn keep(&mut self, wanted: &[Tile]) {
        self.tiles.retain(|tile, _| wanted.contains(tile));
    }

    #[must_use]
    pub fn get(&self, tile: Tile) -> Option<&T> {
        self.tiles.get(&tile).map(|(_, picture)| picture)
    }

    pub fn tiles(&self) -> impl Iterator<Item = Tile> + '_ {
        self.tiles.keys().copied()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    pub fn get_mut(&mut self, tile: Tile) -> Option<&mut T> {
        self.tiles.get_mut(&tile).map(|(_, picture)| picture)
    }

    pub fn clear(&mut self) {
        self.tiles.clear();
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Task<S> {
    pub viewer: u64,
    pub stamp: Stamp,
    pub tile: Tile,
    pub source: S,
}

#[derive(Debug)]
struct Wish<S> {
    viewer: u64,
    stamp: Stamp,
    source: S,
    tiles: VecDeque<Tile>,
}

#[derive(Debug)]
pub struct Wishes<S> {
    waiting: VecDeque<Wish<S>>,
    under_way: Vec<(u64, Stamp, Tile)>,
}

impl<S> Default for Wishes<S> {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            under_way: Vec::new(),
        }
    }
}

impl<S: Clone> Wishes<S> {
    pub fn set(&mut self, viewer: u64, stamp: Stamp, source: S, tiles: Vec<Tile>) {
        self.waiting.retain(|wish| wish.viewer != viewer);
        let started = |tile: &Tile| self.under_way.contains(&(viewer, stamp, *tile));
        let tiles: VecDeque<Tile> = tiles.into_iter().filter(|tile| !started(tile)).collect();
        let to_start: usize = self.waiting.iter().map(|wish| wish.tiles.len()).sum();
        self.under_way.reserve(to_start.saturating_add(tiles.len()));
        if !tiles.is_empty() {
            self.waiting.push_back(Wish {
                viewer,
                stamp,
                source,
                tiles,
            });
        }
    }

    pub fn forget(&mut self, viewer: u64) {
        self.waiting.retain(|wish| wish.viewer != viewer);
        self.under_way.retain(|(started, _, _)| *started != viewer);
    }

    pub fn start_next(&mut self) -> Option<Task<S>> {
        let mut wish = self.waiting.pop_front()?;
        let tile = wish.tiles.pop_front()?;
        let task = Task {
            viewer: wish.viewer,
            stamp: wish.stamp,
            tile,
            source: wish.source.clone(),
        };
        if !wish.tiles.is_empty() {
            self.waiting.push_back(wish);
        }
        self.under_way.push((task.viewer, task.stamp, tile));
        Some(task)
    }

    pub fn finished(&mut self, viewer: u64, stamp: Stamp, tile: Tile) {
        self.under_way.retain(|entry| *entry != (viewer, stamp, tile));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Tile = Tile { column: 0, row: 0 };
    const SECOND: Tile = Tile { column: 0, row: 1 };

    fn stamp(revision: u64, page: usize, zoom: f64) -> Stamp {
        Stamp { revision, page, zoom }
    }

    #[test]
    fn an_old_tile_stays_until_its_replacement_arrives() {
        let mut store = TileStore::default();
        store.show(stamp(1, 0, 2.0));
        assert!(store.put(FIRST, stamp(1, 0, 2.0), "old"));
        store.show(stamp(2, 0, 2.0));
        assert_eq!(store.missing(&[FIRST, SECOND]), [FIRST, SECOND]);
        assert_eq!(store.get_mut(FIRST), Some(&mut "old"));
        assert!(store.put(FIRST, stamp(2, 0, 2.0), "new"));
        assert_eq!(store.get_mut(FIRST), Some(&mut "new"));
        assert_eq!(store.missing(&[FIRST, SECOND]), [SECOND]);
        assert_eq!(store.stamp(), stamp(2, 0, 2.0));
    }

    #[test]
    fn a_late_old_tile_never_covers_a_newer_one() {
        let mut store = TileStore::default();
        store.show(stamp(2, 0, 2.0));
        assert!(store.put(FIRST, stamp(2, 0, 2.0), "new"));
        assert!(!store.put(FIRST, stamp(1, 0, 2.0), "old"));
        assert_eq!(store.get_mut(FIRST), Some(&mut "new"));
    }

    #[test]
    fn another_page_or_zoom_starts_empty() {
        for next in [stamp(1, 1, 2.0), stamp(1, 0, 3.0)] {
            let mut store = TileStore::default();
            store.show(stamp(1, 0, 2.0));
            store.put(FIRST, stamp(1, 0, 2.0), "old");
            store.show(next);
            assert_eq!(store.get_mut(FIRST), None);
            assert!(!store.put(FIRST, stamp(1, 0, 2.0), "late"));
        }
    }

    #[test]
    fn tiles_out_of_reach_are_dropped() {
        let mut store = TileStore::default();
        store.put(FIRST, Stamp::default(), "first");
        store.put(SECOND, Stamp::default(), "second");
        store.keep(&[SECOND]);
        assert_eq!(store.get_mut(FIRST), None);
        assert_eq!(store.get_mut(SECOND), Some(&mut "second"));
        store.clear();
        assert_eq!(store.missing(&[FIRST, SECOND]), [FIRST, SECOND]);
    }

    #[test]
    fn viewers_take_turns_and_keep_their_order() {
        let mut wishes = Wishes::default();
        wishes.set(1, stamp(1, 0, 1.0), "a", vec![FIRST, SECOND]);
        wishes.set(2, stamp(1, 0, 1.0), "b", vec![SECOND]);
        let order: Vec<_> = std::iter::from_fn(|| wishes.start_next())
            .map(|task| (task.viewer, task.tile, task.source))
            .collect();
        assert_eq!(order, [(1, FIRST, "a"), (2, SECOND, "b"), (1, SECOND, "a")]);
    }

    #[test]
    fn a_new_wish_replaces_the_old_one() {
        let mut wishes = Wishes::default();
        wishes.set(1, stamp(1, 0, 1.0), "old", vec![FIRST, SECOND]);
        wishes.set(1, stamp(2, 0, 1.0), "new", vec![SECOND]);
        let task = wishes.start_next().unwrap();
        assert_eq!((task.stamp.revision, task.tile, task.source), (2, SECOND, "new"));
        assert_eq!(wishes.start_next(), None);
    }

    #[test]
    fn a_tile_is_not_drawn_twice_at_once() {
        let mut wishes = Wishes::default();
        let now = stamp(1, 0, 1.0);
        wishes.set(1, now, "a", vec![FIRST]);
        assert_eq!(wishes.start_next().map(|task| task.tile), Some(FIRST));
        wishes.set(1, now, "a", vec![FIRST, SECOND]);
        assert_eq!(wishes.start_next().map(|task| task.tile), Some(SECOND));
        assert_eq!(wishes.start_next(), None);
        wishes.finished(1, now, FIRST);
        wishes.set(1, now, "a", vec![FIRST, SECOND]);
        assert_eq!(wishes.start_next().map(|task| task.tile), Some(FIRST));
        assert_eq!(wishes.start_next(), None);
    }

    #[test]
    fn starting_a_tile_needs_no_new_memory() {
        let mut wishes = Wishes::default();
        let rows = |count: u32| {
            (0..count)
                .map(|row| Tile { column: 0, row })
                .collect::<Vec<Tile>>()
        };
        wishes.set(1, stamp(1, 0, 1.0), "a", rows(100));
        assert!(wishes.under_way.capacity() >= 100);
        wishes.set(2, stamp(1, 0, 1.0), "b", rows(70));
        let room = wishes.under_way.capacity();
        assert!(room >= 170);
        for _ in 0..170 {
            assert!(wishes.start_next().is_some());
        }
        assert_eq!(wishes.start_next(), None);
        assert_eq!(wishes.under_way.capacity(), room);
    }

    #[test]
    fn a_viewer_that_left_gets_nothing() {
        let mut wishes = Wishes::default();
        wishes.set(1, stamp(1, 0, 1.0), "a", vec![FIRST]);
        wishes.set(2, stamp(1, 0, 1.0), "b", vec![FIRST]);
        wishes.forget(1);
        assert_eq!(wishes.start_next().map(|task| task.viewer), Some(2));
        assert_eq!(wishes.start_next(), None);
        wishes.forget(2);
        wishes.set(2, stamp(1, 0, 1.0), "c", vec![FIRST]);
        assert_eq!(wishes.start_next().map(|task| task.source), Some("c"));
    }
}
