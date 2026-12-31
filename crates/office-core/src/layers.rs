// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::drawing::{Stamp, TileStore};
use crate::tiles::{Area, Gap, Piece, Scene, Sight, Tile};

const DRAW_LARGER_FROM: f64 = 1.6;
const DRAW_SMALLER_FROM: f64 = 0.7;
const MOST_OLD_LAYERS: usize = 3;

fn zoom_to_draw(drawn: f64, live: f64, zooming: bool) -> f64 {
    let scale = live / drawn;
    if zooming && scale < DRAW_SMALLER_FROM {
        live * DRAW_SMALLER_FROM
    } else if zooming && scale <= DRAW_LARGER_FROM {
        drawn
    } else {
        live
    }
}

#[derive(Clone, Copy, Debug)]
struct Still {
    sight: Sight,
    from: (f64, f64),
    zoom: f64,
}

impl Still {
    fn grown(&self, now: &Sight) -> f64 {
        now.zoom / self.zoom
    }

    fn moved(&self, now: &Sight) -> (f64, f64) {
        let grown = self.grown(now);
        (
            now.window.x - self.from.0 * grown,
            now.window.y - self.from.1 * grown,
        )
    }

    fn sight(&self, now: &Sight) -> Sight {
        let (grown, (dx, dy)) = (self.grown(now), self.moved(now));
        let Sight {
            page,
            zoom,
            window,
            gap,
        } = self.sight;
        Sight {
            page,
            zoom: zoom * grown,
            window: Area::new(
                window.x * grown + dx,
                window.y * grown + dy,
                now.window.width,
                now.window.height,
            ),
            gap: Gap {
                at: gap.at * grown,
                height: gap.height,
            },
        }
    }

    fn is_near(&self, now: &Sight) -> bool {
        let (dx, dy) = self.moved(now);
        dx.abs() < now.window.width / 2.0 && dy.abs() < now.window.height / 2.0
    }
}

#[derive(Debug)]
struct Layer<T> {
    number: u32,
    tiles: TileStore<T>,
    still: Option<Still>,
}

impl<T> Layer<T> {
    fn numbered(number: u32) -> Self {
        Self {
            number,
            tiles: TileStore::default(),
            still: None,
        }
    }

    fn sight(&self, now: &Sight) -> Sight {
        self.still.map_or(*now, |still| still.sight(now))
    }

    fn scene(&self, now: &Sight) -> Scene {
        self.sight(now).scene(self.tiles.stamp().zoom)
    }

    fn hold_still(&mut self, before: &Sight, now: &Sight) {
        self.still = Some(Still {
            sight: self.sight(before),
            from: (now.window.x, now.window.y),
            zoom: now.zoom,
        });
    }

    fn is_near(&self, now: &Sight) -> bool {
        self.still.is_none_or(|still| still.is_near(now))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub layer: u32,
    pub piece: Piece,
    pub stretched: bool,
}

#[derive(Debug)]
pub struct Layers<T> {
    front: Layer<T>,
    old: Vec<Layer<T>>,
    sight: Sight,
    wrapped_in: u64,
}

impl<T> Default for Layers<T> {
    fn default() -> Self {
        Self {
            front: Layer::numbered(0),
            old: Vec::new(),
            sight: Sight::default(),
            wrapped_in: 0,
        }
    }
}

impl<T> Layers<T> {
    #[must_use]
    pub fn stamp(&self) -> Stamp {
        self.front.tiles.stamp()
    }

    #[must_use]
    pub fn number(&self) -> u32 {
        self.front.number
    }

    pub fn show(&mut self, revision: u64, page: usize, sight: Sight, zooming: bool) {
        let before = self.stamp();
        let zoom = zoom_to_draw(before.zoom, sight.zoom, zooming);
        let now = Stamp { revision, page, zoom };
        let wrapped_anew = sight.page.0.total_cmp(&self.sight.page.0).is_ne();
        if page != before.page {
            self.clear();
            self.wrapped_in = revision;
        } else if wrapped_anew || !now.same_place(&before) {
            self.set_aside();
        }
        if wrapped_anew {
            self.wrapped_in = revision;
            for layer in &mut self.old {
                layer.hold_still(&self.sight, &sight);
            }
        }
        self.front.tiles.show(now);
        self.sight = sight;
        self.old.retain(|layer| layer.is_near(&sight));
        for layer in &mut self.old {
            let seen = layer.scene(&sight).wanted(0.0);
            layer.tiles.keep(&seen);
        }
    }

    fn set_aside(&mut self) {
        let next = Layer::numbered(self.front.number.wrapping_add(1));
        let front = std::mem::replace(&mut self.front, next);
        if self.whole().is_some() && !front.tiles.is_empty() {
            self.old.push(front);
        }
        if self.old.len() > MOST_OLD_LAYERS {
            self.old.remove(1);
        }
    }

    #[must_use]
    pub fn wanted(&self, margin: f64) -> Vec<Tile> {
        self.wanted_around(margin, margin)
    }

    #[must_use]
    pub fn wanted_around(&self, across: f64, down: f64) -> Vec<Tile> {
        self.front.scene(&self.sight).wanted_around(across, down)
    }

    pub fn keep(&mut self, wanted: &[Tile]) {
        self.front.tiles.keep(wanted);
    }

    #[must_use]
    pub fn missing(&self, wanted: &[Tile]) -> Vec<Tile> {
        self.front.tiles.missing(wanted)
    }

    pub fn put(&mut self, tile: Tile, stamp: Stamp, picture: T) -> bool {
        stamp.revision >= self.wrapped_in && self.front.tiles.put(tile, stamp, picture)
    }

    pub fn get_mut(&mut self, tile: Tile) -> Option<&mut T> {
        self.front.tiles.get_mut(tile)
    }

    fn covers(&self, seen: &[Tile], ready: impl Fn(&T) -> bool) -> bool {
        let there = |tile: &Tile| self.front.tiles.get(*tile).is_some_and(&ready);
        seen.iter().all(there)
    }

    pub fn drop_covered(&mut self, ready: impl Fn(&T) -> bool) {
        if self.covers(&self.wanted(0.0), ready) {
            self.old.clear();
        }
    }

    pub fn is_filled(&self, ready: impl Fn(&T) -> bool) -> bool {
        let seen = self.wanted(0.0);
        self.missing(&seen).is_empty() && self.covers(&seen, ready)
    }

    #[must_use]
    pub fn whole(&self) -> Option<u64> {
        let waits = self.old.iter().any(|layer| layer.still.is_some());
        (!waits).then_some(self.stamp().revision)
    }

    #[must_use]
    pub fn held(&self) -> Vec<(u32, Tile)> {
        self.old
            .iter()
            .chain([&self.front])
            .flat_map(|layer| layer.tiles.tiles().map(|tile| (layer.number, tile)))
            .collect()
    }

    #[must_use]
    pub fn shown(&self) -> Vec<Shown> {
        let front = self.whole().map(|_| &self.front);
        let mut shown = Vec::new();
        for layer in self.old.iter().chain(front) {
            let scene = layer.scene(&self.sight);
            let pieces = scene.pieces().into_iter();
            let held = pieces.filter(|piece| layer.tiles.get(piece.tile).is_some());
            shown.extend(held.map(|piece| Shown {
                layer: layer.number,
                piece,
                stretched: scene.scale.total_cmp(&1.0).is_ne(),
            }));
        }
        shown
    }

    pub fn clear(&mut self) {
        self.old.clear();
        self.front = Layer::numbered(self.front.number.wrapping_add(1));
        self.wrapped_in = 0;
    }
}

#[cfg(test)]
mod tests;
