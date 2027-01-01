// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::numbers::pixels;

pub const TILE: u32 = 512;
const SIDE: f64 = TILE as f64;
const MOST_TILES: usize = 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    #[must_use]
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    #[must_use]
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    #[must_use]
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        !(self.width > 0.0 && self.height > 0.0)
    }

    #[must_use]
    pub fn overlap(&self, other: &Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let width = (self.right().min(other.right()) - x).max(0.0);
        let height = (self.bottom().min(other.bottom()) - y).max(0.0);
        Self { x, y, width, height }
    }

    #[must_use]
    pub fn moved(&self, dx: f64, dy: f64) -> Self {
        Self::new(self.x + dx, self.y + dy, self.width, self.height)
    }

    #[must_use]
    pub fn scaled(&self, by: f64) -> Self {
        Self::new(self.x * by, self.y * by, self.width * by, self.height * by)
    }

    #[must_use]
    pub fn grown(&self, across: f64, down: f64) -> Self {
        Self::new(
            self.x - across,
            self.y - down,
            self.width + 2.0 * across,
            self.height + 2.0 * down,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tile {
    pub column: u32,
    pub row: u32,
}

impl Tile {
    #[must_use]
    pub fn area(self) -> Area {
        Area::new(
            f64::from(self.column) * SIDE,
            f64::from(self.row) * SIDE,
            SIDE,
            SIDE,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gap {
    pub at: f64,
    pub height: f64,
}

impl Gap {
    #[must_use]
    pub fn to_view(&self, y: f64) -> f64 {
        if y < self.at {
            y
        } else {
            y + self.height
        }
    }

    #[must_use]
    pub fn to_paper(&self, y: f64) -> f64 {
        if y < self.at {
            y
        } else {
            (y - self.height).max(self.at)
        }
    }

    fn bands(&self, paper: &Area) -> [(Area, f64); 2] {
        let cut = if self.height > 0.0 {
            self.at.clamp(0.0, paper.height)
        } else {
            paper.height
        };
        [
            (Area::new(0.0, 0.0, paper.width, cut), 0.0),
            (Area::new(0.0, cut, paper.width, paper.height - cut), self.height),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub tile: Tile,
    pub source: Area,
    pub target: Area,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sight {
    pub page: (f64, f64),
    pub zoom: f64,
    pub window: Area,
    pub gap: Gap,
}

impl Sight {
    #[must_use]
    pub fn scene(&self, drawn_at: f64) -> Scene {
        let (width, height) = (self.page.0 * drawn_at, self.page.1 * drawn_at);
        if drawn_at.total_cmp(&self.zoom).is_eq() {
            return Scene::new(width, height, self.window, self.gap);
        }
        let scale = self.zoom / drawn_at;
        Scene {
            paper: Area::new(0.0, 0.0, width.ceil(), height.ceil()),
            window: self.window.scaled(1.0 / scale),
            gap: Gap {
                at: self.gap.at / scale,
                height: self.gap.height / scale,
            },
            scale,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    pub paper: Area,
    pub window: Area,
    pub gap: Gap,
    pub scale: f64,
}

impl Scene {
    #[must_use]
    pub fn new(width: f64, height: f64, window: Area, gap: Gap) -> Self {
        let window = Area::new(
            window.x.round(),
            window.y.round(),
            window.width.ceil(),
            window.height.ceil(),
        );
        let gap = Gap {
            at: gap.at.round(),
            height: gap.height.round(),
        };
        Self {
            paper: Area::new(0.0, 0.0, width.ceil(), height.ceil()),
            window,
            gap,
            scale: 1.0,
        }
    }

    #[must_use]
    pub fn pieces(&self) -> Vec<Piece> {
        let mut pieces = Vec::new();
        for (band, shift) in self.gap.bands(&self.paper) {
            let seen = band.overlap(&self.window.moved(0.0, -shift));
            for tile in tiles_over(&seen) {
                let part = tile.area().overlap(&seen);
                pieces.push(Piece {
                    tile,
                    source: part.moved(-tile.area().x, -tile.area().y),
                    target: part
                        .moved(-self.window.x, shift - self.window.y)
                        .scaled(self.scale),
                });
            }
        }
        pieces
    }

    #[must_use]
    pub fn wanted(&self, margin: f64) -> Vec<Tile> {
        self.wanted_around(margin, margin)
    }

    #[must_use]
    pub fn wanted_around(&self, across: f64, down: f64) -> Vec<Tile> {
        let around = self.window.grown(across, down);
        let mut tiles: Vec<(Tile, f64)> = Vec::new();
        for (band, shift) in self.gap.bands(&self.paper) {
            let window = self.window.moved(0.0, -shift);
            let near = band.overlap(&around.moved(0.0, -shift));
            tiles.extend(tiles_over(&near).map(|tile| (tile, distance(&tile.area(), &window))));
        }
        tiles.sort_by(|a, b| {
            a.1.total_cmp(&b.1)
                .then(a.0.row.cmp(&b.0.row))
                .then(a.0.column.cmp(&b.0.column))
        });
        let mut wanted: Vec<Tile> = Vec::with_capacity(tiles.len());
        for (tile, _) in tiles {
            if !wanted.contains(&tile) {
                wanted.push(tile);
            }
        }
        wanted
    }
}

fn distance(tile: &Area, window: &Area) -> f64 {
    if !tile.overlap(window).is_empty() {
        return -1.0;
    }
    let dx = (window.x - tile.right()).max(tile.x - window.right()).max(0.0);
    let dy = (window.y - tile.bottom()).max(tile.y - window.bottom()).max(0.0);
    dx + dy
}

fn tiles_over(area: &Area) -> impl Iterator<Item = Tile> {
    let (columns, rows) = if area.is_empty() {
        (0..0, 0..0)
    } else {
        (span(area.x, area.right()), span(area.y, area.bottom()))
    };
    rows.flat_map(move |row| columns.clone().map(move |column| Tile { column, row }))
        .take(MOST_TILES)
}

fn span(from: f64, to: f64) -> std::ops::Range<u32> {
    pixels((from / SIDE).floor())..pixels((to / SIDE).ceil())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_GAP: Gap = Gap { at: 0.0, height: 0.0 };

    fn tile(column: u32, row: u32) -> Tile {
        Tile { column, row }
    }

    fn scene(window: Area, gap: Gap) -> Scene {
        Scene::new(1080.0, 5000.0, window, gap)
    }

    fn covered(pieces: &[Piece]) -> f64 {
        pieces.iter().map(|p| p.target.width * p.target.height).sum()
    }

    #[test]
    fn pieces_fill_the_window_and_nothing_else() {
        let pieces = scene(Area::new(0.0, 300.0, 1080.0, 1000.0), NO_GAP).pieces();
        assert!((covered(&pieces) - (1080.0 * 1000.0)).abs() < 1e-9);
        assert_eq!(pieces.len(), 9);
        assert_eq!(
            pieces[0],
            Piece {
                tile: tile(0, 0),
                source: Area::new(0.0, 300.0, 512.0, 212.0),
                target: Area::new(0.0, 0.0, 512.0, 212.0)
            }
        );
        assert_eq!(
            pieces[8],
            Piece {
                tile: tile(2, 2),
                source: Area::new(0.0, 0.0, 56.0, 276.0),
                target: Area::new(1024.0, 724.0, 56.0, 276.0)
            }
        );
    }

    #[test]
    fn a_window_moved_right_shows_the_paper_from_there() {
        let pieces = scene(Area::new(600.0, 0.0, 300.0, 200.0), NO_GAP).pieces();
        assert_eq!(
            pieces,
            [Piece {
                tile: tile(1, 0),
                source: Area::new(88.0, 0.0, 300.0, 200.0),
                target: Area::new(0.0, 0.0, 300.0, 200.0)
            }]
        );
    }

    #[test]
    fn a_window_above_the_paper_leaves_room_for_the_title() {
        let pieces = scene(Area::new(0.0, -200.0, 1080.0, 700.0), NO_GAP).pieces();
        assert!((covered(&pieces) - (1080.0 * 500.0)).abs() < 1e-9);
        assert!(pieces.iter().all(|p| p.target.y >= 200.0));
    }

    #[test]
    fn a_window_past_the_paper_shows_nothing() {
        assert_eq!(
            scene(Area::new(0.0, 5000.0, 1080.0, 700.0), NO_GAP)
                .pieces()
                .len(),
            0
        );
        assert_eq!(
            scene(Area::new(1080.0, 0.0, 1080.0, 700.0), NO_GAP)
                .pieces()
                .len(),
            0
        );
    }

    #[test]
    fn a_gap_cuts_the_tile_it_opens_in() {
        let pieces = scene(
            Area::new(0.0, 0.0, 500.0, 800.0),
            Gap {
                at: 100.0,
                height: 400.0,
            },
        )
        .pieces();
        assert_eq!(
            pieces,
            [
                Piece {
                    tile: tile(0, 0),
                    source: Area::new(0.0, 0.0, 500.0, 100.0),
                    target: Area::new(0.0, 0.0, 500.0, 100.0)
                },
                Piece {
                    tile: tile(0, 0),
                    source: Area::new(0.0, 100.0, 500.0, 300.0),
                    target: Area::new(0.0, 500.0, 500.0, 300.0)
                },
            ]
        );
    }

    #[test]
    fn a_gap_past_the_end_shows_the_whole_paper() {
        let far = Gap {
            at: 9000.0,
            height: 400.0,
        };
        let window = Area::new(0.0, 4500.0, 1080.0, 1000.0);
        assert!((covered(&scene(window, far).pieces()) - (1080.0 * 500.0)).abs() < 1e-9);
    }

    #[test]
    fn a_scrolled_window_shows_the_paper_below_the_gap() {
        let gap = Gap {
            at: 600.0,
            height: 400.0,
        };
        let below = scene(Area::new(0.0, 1500.0, 500.0, 300.0), gap);
        assert_eq!(
            below.pieces(),
            [Piece {
                tile: tile(0, 2),
                source: Area::new(0.0, 76.0, 500.0, 300.0),
                target: Area::new(0.0, 0.0, 500.0, 300.0)
            }]
        );
        assert_eq!(below.wanted(0.0), [tile(0, 2)]);
        assert_eq!(below.wanted(600.0)[0], tile(0, 2));
        assert_eq!(
            below.wanted(100.0),
            [tile(0, 2), tile(1, 2), tile(0, 1), tile(1, 1)]
        );
    }

    #[test]
    fn a_window_that_moves_one_way_wants_nothing_beside_that_way() {
        let scene = scene(Area::new(600.0, 600.0, 300.0, 300.0), NO_GAP);
        assert_eq!(scene.wanted_around(0.0, 0.0), [tile(1, 1)]);
        assert_eq!(
            scene.wanted_around(SIDE, 0.0),
            [tile(1, 1), tile(0, 1), tile(2, 1)]
        );
        assert_eq!(
            scene.wanted_around(0.0, SIDE),
            [tile(1, 1), tile(1, 0), tile(1, 2)]
        );
    }

    #[test]
    fn a_tile_is_as_far_as_both_its_ways() {
        let window = Area::new(600.0, 600.0, 100.0, 100.0);
        assert!((distance(&tile(0, 0).area(), &window) - (88.0 + 88.0)).abs() < 1e-9);
        assert!((distance(&tile(3, 0).area(), &window) - (836.0 + 88.0)).abs() < 1e-9);
        assert!((distance(&tile(2, 4).area(), &window) - (324.0 + 1348.0)).abs() < 1e-9);
        assert!((distance(&tile(1, 1).area(), &window) - -1.0).abs() < 1e-9);
    }

    #[test]
    fn a_window_inside_the_gap_shows_no_paper() {
        let gap = Gap {
            at: 1000.0,
            height: 900.0,
        };
        assert_eq!(
            scene(Area::new(0.0, 1000.0, 1080.0, 900.0), gap).pieces().len(),
            0
        );
    }

    #[test]
    fn half_pixels_never_reach_the_screen() {
        let pieces = scene(
            Area::new(0.4, 99.6, 700.2, 300.2),
            Gap {
                at: 200.4,
                height: 50.6,
            },
        )
        .pieces();
        for piece in pieces {
            for value in [
                piece.source.x,
                piece.source.y,
                piece.target.x,
                piece.target.y,
                piece.target.height,
            ] {
                assert!(value.fract().abs() < 1e-9, "{piece:?}");
            }
        }
    }

    #[test]
    fn a_page_drawn_at_another_zoom_is_stretched_over_the_same_window() {
        let sight = Sight {
            page: (540.0, 2500.0),
            zoom: 3.0,
            window: Area::new(300.0, 900.0, 1080.0, 1500.0),
            gap: Gap {
                at: 1200.0,
                height: 150.0,
            },
        };
        let scene = sight.scene(2.0);
        assert_eq!(scene.paper, Area::new(0.0, 0.0, 1080.0, 5000.0));
        let pieces = scene.pieces();
        assert_eq!(
            pieces[0],
            Piece {
                tile: tile(0, 1),
                source: Area::new(200.0, 88.0, 312.0, 200.0),
                target: Area::new(0.0, 0.0, 468.0, 300.0)
            }
        );
        let below = pieces.iter().find(|piece| piece.target.y > 300.0).unwrap();
        assert_eq!(
            *below,
            Piece {
                tile: tile(0, 1),
                source: Area::new(200.0, 288.0, 312.0, 224.0),
                target: Area::new(0.0, 450.0, 468.0, 336.0)
            }
        );
        assert!((covered(&pieces) - (1080.0 * (1500.0 - 150.0))).abs() < 1e-9);
    }

    #[test]
    fn a_page_drawn_at_its_own_zoom_stays_on_whole_pixels() {
        let sight = Sight {
            page: (360.3, 1000.0),
            zoom: 3.0,
            window: Area::new(0.0, 99.6, 1080.0, 1000.0),
            gap: NO_GAP,
        };
        assert_eq!(
            sight.scene(3.0),
            Scene::new(1080.9, 3000.0, Area::new(0.0, 99.6, 1080.0, 1000.0), NO_GAP)
        );
        assert!((sight.scene(3.0).window.y - 100.0).abs() < 1e-9);
        assert_eq!(sight.scene(1.5).paper, Area::new(0.0, 0.0, 541.0, 1500.0));
        assert!((sight.scene(1.5).window.y - 49.8).abs() < 1e-9);
    }

    #[test]
    fn tiles_in_sight_are_wanted_first() {
        let wanted = scene(Area::new(0.0, 1024.0, 512.0, 512.0), NO_GAP).wanted(400.0);
        assert_eq!(
            wanted,
            [
                tile(0, 2),
                tile(0, 1),
                tile(1, 1),
                tile(1, 2),
                tile(0, 3),
                tile(1, 3)
            ]
        );
        let low = scene(Area::new(0.0, 1200.0, 400.0, 300.0), NO_GAP).wanted(400.0);
        assert_eq!(
            low,
            [
                tile(0, 2),
                tile(0, 3),
                tile(1, 2),
                tile(1, 3),
                tile(0, 1),
                tile(1, 1)
            ]
        );
    }

    #[test]
    fn a_tile_on_both_sides_of_the_gap_is_wanted_once() {
        let wanted = scene(
            Area::new(0.0, 0.0, 500.0, 800.0),
            Gap {
                at: 100.0,
                height: 400.0,
            },
        )
        .wanted(0.0);
        assert_eq!(wanted, [tile(0, 0)]);
    }

    #[test]
    fn the_last_tiles_end_with_the_paper() {
        let paper = Area::new(0.0, 0.0, 1080.0, 1000.0);
        assert_eq!(
            tile(2, 1).area().overlap(&paper),
            Area::new(1024.0, 512.0, 56.0, 488.0)
        );
        assert_eq!(
            tile(0, 0).area().overlap(&paper),
            Area::new(0.0, 0.0, 512.0, 512.0)
        );
    }

    #[test]
    fn a_place_keeps_its_line_when_the_gap_opens() {
        let gap = Gap {
            at: 100.0,
            height: 40.0,
        };
        assert!((gap.to_view(99.0) - 99.0).abs() < 1e-9);
        assert!((gap.to_view(100.0) - 140.0).abs() < 1e-9);
        assert!((gap.to_paper(99.0) - 99.0).abs() < 1e-9);
        assert!((gap.to_paper(120.0) - 100.0).abs() < 1e-9);
        assert!((gap.to_paper(150.0) - 110.0).abs() < 1e-9);
    }

    #[test]
    fn an_absurd_window_asks_for_a_bounded_number_of_tiles() {
        let huge = Area::new(0.0, 0.0, f64::MAX, f64::MAX);
        let scene = Scene::new(f64::MAX, f64::MAX, huge, NO_GAP);
        assert_eq!(scene.pieces().len(), MOST_TILES);
        assert_eq!(scene.wanted(0.0).len(), MOST_TILES);
    }

    #[test]
    fn nothing_overlaps_an_empty_area() {
        assert!(Area::new(0.0, 0.0, 10.0, 0.0).is_empty());
        assert!(Area::new(0.0, 0.0, f64::NAN, 10.0).is_empty());
        assert!(Area::new(0.0, 0.0, 10.0, 10.0)
            .overlap(&Area::new(10.0, 0.0, 10.0, 10.0))
            .is_empty());
    }
}
