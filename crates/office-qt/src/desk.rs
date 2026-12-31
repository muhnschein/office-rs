// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::heap::{self, Exhausted};
use crate::{document, page_view};
use office_core::Limits;
use office_engine::{Drawn, Found, Painter, View};
use qmetaobject::queued_callback;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

const DRAWING_THREADS: usize = 2;

static VIEWS: Mutex<BTreeMap<i32, Arc<View>>> = Mutex::new(BTreeMap::new());
static FOUND: Mutex<BTreeMap<i32, Seen>> = Mutex::new(BTreeMap::new());
static PAINTER: OnceLock<Option<Painter>> = OnceLock::new();
static LIMITS: OnceLock<Limits> = OnceLock::new();
static LAST_NUMBER: AtomicI32 = AtomicI32::new(0);

pub type Seen = (Arc<Found>, usize);

pub fn next_number() -> i32 {
    LAST_NUMBER.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
}

fn views() -> MutexGuard<'static, BTreeMap<i32, Arc<View>>> {
    VIEWS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn publish(document: i32, view: Arc<View>) {
    let old = views().insert(document, view);
    drop(old);
}

pub fn withdraw(document: i32) {
    let old = views().remove(&document);
    drop(old);
}

pub fn view(document: i32) -> Option<Arc<View>> {
    views().get(&document).cloned()
}

fn all_found() -> MutexGuard<'static, BTreeMap<i32, Seen>> {
    FOUND.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn publish_found(finder: i32, seen: Seen) {
    let old = all_found().insert(finder, seen);
    drop(old);
}

pub fn withdraw_found(finder: i32) {
    let old = all_found().remove(&finder);
    drop(old);
}

pub fn found(finder: i32) -> Option<Seen> {
    all_found().get(&finder).cloned()
}

pub fn painter() -> Option<&'static Painter> {
    let start = || {
        let deliver = queued_callback(|(drawn, pixels): (Drawn, Vec<u32>)| page_view::deliver(drawn, pixels));
        let tell = move |mut drawn: Drawn| {
            let pixels = drawn.raster.take_argb();
            deliver((drawn, pixels));
        };
        Painter::start(DRAWING_THREADS, heap::limit_drawing_thread, tell).ok()
    };
    PAINTER.get_or_init(start).as_ref()
}

pub fn limits() -> Limits {
    *LIMITS.get_or_init(|| {
        let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let limits = Limits::for_meminfo(&meminfo);
        heap::set_budget(limits.heap_bytes);
        let tell = queued_callback(document::run_short);
        let watch = move || {
            let mut exhausted = Exhausted::default();
            while !exhausted.documents {
                exhausted = heap::wait_until_exhausted(exhausted);
                tell(exhausted);
            }
        };
        let watcher = std::thread::Builder::new().name("memory".to_owned()).spawn(watch);
        drop(watcher);
        limits
    })
}
