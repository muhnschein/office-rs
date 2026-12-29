// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::raster::Raster;
use crate::view::View;
use office_core::drawing::{Stamp, Task, Wishes};
use office_core::tiles::Tile;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use stop::{Wanted, Watch};

const STACK_BYTES: usize = 32 * 1024 * 1024;

pub struct Drawn {
    pub viewer: u64,
    pub stamp: Stamp,
    pub tile: Tile,
    pub raster: Raster,
}

#[derive(Default)]
struct Pinned {
    wishes: Wishes<Arc<View>>,
    viewers: BTreeMap<u64, Wanted>,
}

#[derive(Default)]
struct Board {
    pinned: Mutex<Pinned>,
    changed: Condvar,
}

impl Board {
    fn pinned(&self) -> MutexGuard<'_, Pinned> {
        self.pinned.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next(&self) -> (Task<Arc<View>>, Watch) {
        let mut pinned = self.pinned();
        loop {
            if let Some(task) = pinned.wishes.start_next() {
                let watch = pinned.viewers.entry(task.viewer).or_default().watch();
                return (task, watch);
            }
            pinned = self.changed.wait(pinned).unwrap_or_else(PoisonError::into_inner);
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
                    let (task, watch) = board.next();
                    if let Some(drawn) = watch.run(|| draw(task)) {
                        tell(drawn);
                    }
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
        self.board.pinned().wishes.set(viewer, stamp, view, tiles);
        self.board.changed.notify_all();
    }

    pub fn delivered(&self, viewer: u64, stamp: Stamp, tile: Tile) {
        self.board.pinned().wishes.finished(viewer, stamp, tile);
    }

    pub fn forget(&self, viewer: u64) {
        let mut pinned = self.board.pinned();
        pinned.wishes.forget(viewer);
        pinned.viewers.remove(&viewer);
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
