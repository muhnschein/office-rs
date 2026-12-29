// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::raster::Raster;
use crate::view::View;
use office_core::drawing::{Stamp, Task, Wishes};
use office_core::tiles::Tile;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

pub const STACK_BYTES: usize = 32 * 1024 * 1024;

pub struct Drawn {
    pub viewer: u64,
    pub stamp: Stamp,
    pub tile: Tile,
    pub raster: Raster,
}

#[derive(Default)]
struct Board {
    wishes: Mutex<Wishes<Arc<View>>>,
    changed: Condvar,
}

impl Board {
    fn wishes(&self) -> MutexGuard<'_, Wishes<Arc<View>>> {
        self.wishes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next(&self) -> Task<Arc<View>> {
        let mut wishes = self.wishes();
        loop {
            if let Some(task) = wishes.start_next() {
                return task;
            }
            wishes = self.changed.wait(wishes).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

pub struct Painter {
    board: Arc<Board>,
}

impl Painter {
    pub fn start(
        threads: usize,
        on_start: fn(),
        tell: impl Fn(Drawn) + Clone + Send + 'static,
    ) -> std::io::Result<Painter> {
        let board = Arc::new(Board::default());
        for _ in 0..threads {
            let (board, tell) = (Arc::clone(&board), tell.clone());
            let work = move || {
                on_start();
                loop {
                    tell(draw(board.next()));
                }
            };
            thread::Builder::new()
                .name("drawing".to_owned())
                .stack_size(STACK_BYTES)
                .spawn(work)?;
        }
        Ok(Painter { board })
    }

    pub fn wish(&self, viewer: u64, stamp: Stamp, view: Arc<View>, tiles: Vec<Tile>) {
        self.board.wishes().set(viewer, stamp, view, tiles);
        self.board.changed.notify_all();
    }

    pub fn delivered(&self, viewer: u64, stamp: Stamp, tile: Tile) {
        self.board.wishes().finished(viewer, stamp, tile);
    }

    pub fn forget(&self, viewer: u64) {
        self.board.wishes().forget(viewer);
    }
}

fn draw(task: Task<Arc<View>>) -> Drawn {
    let Task {
        viewer,
        stamp,
        tile,
        source,
    } = task;
    let paint = AssertUnwindSafe(|| source.paint(stamp.page, stamp.zoom, tile));
    Drawn {
        viewer,
        stamp,
        tile,
        raster: catch_unwind(paint).unwrap_or_default(),
    }
}
