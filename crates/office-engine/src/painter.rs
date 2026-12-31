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

pub const STACK_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug)]
pub struct Drawn {
    pub viewer: u64,
    pub stamp: Stamp,
    pub tile: Tile,
    pub raster: Raster,
}

#[derive(Debug, Default)]
struct Pinned {
    wishes: Wishes<Arc<View>>,
    viewers: BTreeMap<u64, Wanted>,
}

#[derive(Debug, Default)]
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
                let viewer = pinned.viewers.get(&task.viewer);
                let watch = viewer.map(Wanted::watch).unwrap_or_default();
                return (task, watch);
            }
            pinned = self.changed.wait(pinned).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[derive(Debug)]
pub struct Painter {
    board: Arc<Board>,
}

impl Painter {
    pub fn start(
        threads: usize,
        on_start: fn(),
        tell: impl Fn(Drawn) + Clone + Send + 'static,
    ) -> std::io::Result<Self> {
        let board = Arc::new(Board::default());
        for _ in 0..threads {
            let (board, tell) = (Arc::clone(&board), tell.clone());
            let work = move || -> ! {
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
        Ok(Self { board })
    }

    pub fn wish(&self, viewer: u64, stamp: Stamp, view: Arc<View>, tiles: Vec<Tile>) {
        let mut pinned = self.board.pinned();
        pinned.viewers.entry(viewer).or_default();
        pinned.wishes.set(viewer, stamp, view, tiles);
        drop(pinned);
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

#[cfg(test)]
mod tests {
    use super::*;
    use office_core::Limits;

    #[test]
    fn a_viewer_is_known_from_its_first_wish_until_it_leaves() {
        let bytes = include_bytes!("../../../tests/documents/budget.xlsx");
        let view = crate::session::view_of("budget.xlsx", bytes, Limits::for_memory(0)).unwrap();
        let painter = Painter::start(0, || {}, |_| {}).unwrap();
        let known = || painter.board.pinned().viewers.contains_key(&7);
        let tile = Tile { column: 0, row: 0 };
        painter.wish(7, Stamp::default(), Arc::new(view), vec![tile]);
        assert!(known());
        painter.forget(7);
        assert!(!known());
    }
}
