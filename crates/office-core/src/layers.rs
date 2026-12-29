// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::drawing::{Stamp, TileStore};
use crate::tiles::{Area, Piece, Scene, Sight, Tile};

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
    seen_from: (f64, f64),
}

#[derive(Debug)]
struct Layer<T> {
    number: u32,
    tiles: TileStore<T>,
    still: Option<Still>,
}

impl<T> Layer<T> {
    fn numbered(number: u32) -> Layer<T> {
        Layer {
            number,
            tiles: TileStore::default(),
            still: None,
        }
    }

    fn moved(&self, now: &Sight) -> (f64, f64) {
        self.still.map_or((0.0, 0.0), |still| {
            (now.window.x - still.seen_from.0, now.window.y - still.seen_from.1)
        })
    }

    fn sight(&self, now: &Sight) -> Sight {
        let (dx, dy) = self.moved(now);
        self.still.map_or(*now, |still| Sight {
            window: still.sight.window.moved(dx, dy),
            ..still.sight
        })
    }

    fn scene(&self, now: &Sight) -> Scene {
        self.sight(now).scene(self.tiles.stamp().zoom)
    }

    fn hold_still(&mut self, before: &Sight, window: &Area) {
        self.still = Some(Still {
            sight: self.sight(before),
            seen_from: (window.x, window.y),
        });
    }

    fn is_near(&self, now: &Sight) -> bool {
        let (dx, dy) = self.moved(now);
        dx.abs() < now.window.width / 2.0 && dy.abs() < now.window.height / 2.0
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
}

impl<T> Default for Layers<T> {
    fn default() -> Self {
        Layers {
            front: Layer::numbered(0),
            old: Vec::new(),
            sight: Sight::default(),
        }
    }
}

impl<T> Layers<T> {
    pub fn stamp(&self) -> Stamp {
        self.front.tiles.stamp()
    }

    pub fn number(&self) -> u32 {
        self.front.number
    }

    pub fn show(&mut self, revision: u64, page: usize, sight: Sight, zooming: bool) {
        let before = self.stamp();
        let zoom = zoom_to_draw(before.zoom, sight.zoom, zooming);
        let wrapped_anew = sight.page.0 != self.sight.page.0;
        if page != before.page {
            self.clear();
        } else if wrapped_anew || zoom != before.zoom {
            self.set_aside();
        }
        if wrapped_anew {
            for layer in &mut self.old {
                layer.hold_still(&self.sight, &sight.window);
            }
        }
        self.front.tiles.show(Stamp { revision, page, zoom });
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
        if !front.tiles.is_empty() {
            self.old.push(front);
        }
        let too_many = self.old.len().saturating_sub(MOST_OLD_LAYERS);
        self.old.drain(..too_many);
    }

    pub fn wanted(&self, margin: f64) -> Vec<Tile> {
        self.front.scene(&self.sight).wanted(margin)
    }

    pub fn keep(&mut self, wanted: &[Tile]) {
        self.front.tiles.keep(wanted);
    }

    pub fn missing(&self, wanted: &[Tile]) -> Vec<Tile> {
        self.front.tiles.missing(wanted)
    }

    pub fn put(&mut self, tile: Tile, stamp: Stamp, picture: T) -> bool {
        self.front.tiles.put(tile, stamp, picture)
    }

    pub fn get_mut(&mut self, tile: Tile) -> Option<&mut T> {
        self.front.tiles.get_mut(tile)
    }

    pub fn drop_covered(&mut self, ready: impl Fn(&T) -> bool) {
        let there = |tile: &Tile| self.front.tiles.get(*tile).is_some_and(&ready);
        if self.wanted(0.0).iter().all(there) {
            self.old.clear();
        }
    }

    pub fn held(&self) -> Vec<(u32, Tile)> {
        self.old
            .iter()
            .chain([&self.front])
            .flat_map(|layer| layer.tiles.tiles().map(|tile| (layer.number, tile)))
            .collect()
    }

    pub fn shown(&self) -> Vec<Shown> {
        let front = (!self.old.iter().any(|layer| layer.still.is_some())).then_some(&self.front);
        let mut shown = Vec::new();
        for layer in self.old.iter().chain(front) {
            let scene = layer.scene(&self.sight);
            let pieces = scene.pieces().into_iter();
            let held = pieces.filter(|piece| layer.tiles.get(piece.tile).is_some());
            shown.extend(held.map(|piece| Shown {
                layer: layer.number,
                piece,
                stretched: scene.scale != 1.0,
            }));
        }
        shown
    }

    pub fn clear(&mut self) {
        self.old.clear();
        self.front = Layer::numbered(self.front.number.wrapping_add(1));
    }
}

#[cfg(test)]
mod tests;
