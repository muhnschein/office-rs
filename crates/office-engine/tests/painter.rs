// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used)]
use office_core::drawing::Stamp;
use office_core::tiles::{Tile, TILE};
use office_core::Limits;
use office_engine::{view_of, Drawn, Painter, View};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

const HANG: Duration = Duration::from_mins(2);
const FIRST: Tile = Tile { column: 0, row: 0 };
const SECOND: Tile = Tile { column: 1, row: 0 };
const NOW: Stamp = Stamp {
    revision: 1,
    page: 0,
    zoom: 2.0,
};

struct Studio {
    painter: Painter,
    drawn: Receiver<Drawn>,
    view: Arc<View>,
}

impl Studio {
    fn new() -> Self {
        let bytes = include_bytes!("../../../tests/documents/budget.xlsx");
        let view = Arc::new(view_of("budget.xlsx", bytes, Limits::for_memory(0)).unwrap());
        let (tell, drawn) = channel();
        let painter = Painter::start(1, || {}, move |tile| tell.send(tile).unwrap_or_default()).unwrap();
        Self { painter, drawn, view }
    }

    fn wish(&self, viewer: u64, tiles: &[Tile]) {
        self.painter
            .wish(viewer, NOW, Arc::clone(&self.view), tiles.to_vec());
    }

    fn next(&self) -> Drawn {
        self.drawn.recv_timeout(HANG).unwrap()
    }
}

#[test]
fn a_wished_tile_arrives_as_the_view_paints_it() {
    let studio = Studio::new();
    studio.wish(7, &[SECOND]);
    let drawn = studio.next();
    assert_eq!((drawn.viewer, drawn.stamp, drawn.tile), (7, NOW, SECOND));
    assert_eq!((drawn.raster.width, drawn.raster.height), (TILE, TILE));
    assert_eq!(drawn.raster, studio.view.paint(0, 2.0, SECOND));
}

#[test]
fn a_tile_is_drawn_again_only_once_it_was_delivered_or_its_viewer_forgotten() {
    let studio = Studio::new();
    studio.wish(1, &[FIRST]);
    assert_eq!(studio.next().tile, FIRST);
    studio.wish(1, &[FIRST, SECOND]);
    assert_eq!(studio.next().tile, SECOND);
    studio.painter.delivered(1, NOW, FIRST);
    studio.wish(1, &[FIRST, SECOND]);
    assert_eq!(studio.next().tile, FIRST);
    studio.painter.forget(1);
    studio.wish(1, &[FIRST, SECOND]);
    assert_eq!(studio.next().tile, FIRST);
    assert_eq!(studio.next().tile, SECOND);
    assert_eq!(studio.drawn.try_iter().count(), 0);
}
