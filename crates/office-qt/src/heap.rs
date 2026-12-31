// SPDX-License-Identifier: LGPL-2.1-or-later
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};

const BATCH: i64 = 64 * 1024;

static USED: AtomicI64 = AtomicI64::new(0);
static BUDGET: AtomicI64 = AtomicI64::new(i64::MAX / 2);
static EXHAUSTED: Mutex<Exhausted> = Mutex::new(Exhausted {
    documents: false,
    drawing: false,
});
static ALARM: Condvar = Condvar::new();
static NEVER: Condvar = Condvar::new();

thread_local! {
    static UNCOUNTED: Cell<i64> = const { Cell::new(0) };
    static WORK: Cell<Work> = const { Cell::new(Work::App) };
    static TAKEN_HERE: Cell<i64> = const { Cell::new(0) };
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Work {
    App,
    Document,
    Drawing,
}

impl Work {
    fn is_over(self, used: i64, budget: i64) -> bool {
        match self {
            Self::App => false,
            Self::Document => used > budget,
            Self::Drawing => used > drawing_share(budget),
        }
    }
}

fn drawing_share(budget: i64) -> i64 {
    budget.saturating_sub(budget / 8)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Exhausted {
    pub documents: bool,
    pub drawing: bool,
}

#[derive(Debug)]
pub struct CountingHeap;

// SAFETY: all memory comes from `System`, null means refused, and counting neither allocates nor panics.
unsafe impl GlobalAlloc for CountingHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps the contract of `alloc`, which `System` shares.
        counted(size(layout.size()), || unsafe { System.alloc(layout) })
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller keeps the contract of `alloc_zeroed`, which `System` shares.
        counted(size(layout.size()), || unsafe { System.alloc_zeroed(layout) })
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        count(size(layout.size()).wrapping_neg());
        // SAFETY: `at` came from `System` with this `layout`, as all memory here does.
        unsafe { System.dealloc(at, layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, new: usize) -> *mut u8 {
        let change = size(new).wrapping_sub(size(layout.size()));
        // SAFETY: `at` came from `System` with this `layout`, and the caller vouches for `new`.
        counted(change, || unsafe { System.realloc(at, layout, new) })
    }
}

pub fn limit_document_thread() {
    WORK.with(|work| work.set(Work::Document));
}

pub fn limit_drawing_thread() {
    WORK.with(|work| work.set(Work::Drawing));
}

pub fn set_budget(bytes: u64) {
    let bytes = i64::try_from(bytes).unwrap_or(i64::MAX);
    BUDGET.store(bytes.min(i64::MAX / 2), Ordering::Relaxed);
}

pub fn used() -> i64 {
    USED.load(Ordering::Relaxed)
}

pub fn has_drawing_room(bytes: i64) -> bool {
    used().saturating_add(bytes) <= drawing_share(BUDGET.load(Ordering::Relaxed))
}

#[must_use]
pub fn used_bytes() -> u64 {
    u64::try_from(used()).unwrap_or(0)
}

pub fn taken_here() -> i64 {
    TAKEN_HERE.with(Cell::get)
}

pub fn exhausted() -> Exhausted {
    *EXHAUSTED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn wait_until_exhausted(beyond: Exhausted) -> Exhausted {
    let mut exhausted = EXHAUSTED.lock().unwrap_or_else(PoisonError::into_inner);
    while *exhausted == beyond {
        exhausted = ALARM.wait(exhausted).unwrap_or_else(PoisonError::into_inner);
    }
    *exhausted
}

fn size(bytes: usize) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX).min(i64::MAX / 4)
}

fn counted(change: i64, allocate: impl FnOnce() -> *mut u8) -> *mut u8 {
    let at = if count(change) {
        allocate()
    } else {
        std::ptr::null_mut()
    };
    if at.is_null() {
        count(change.wrapping_neg());
    }
    at
}

fn count(change: i64) -> bool {
    TAKEN_HERE.with(|taken| taken.set(taken.get().wrapping_add(change)));
    let uncounted = UNCOUNTED.with(Cell::get).wrapping_add(change);
    if uncounted.abs() < BATCH {
        UNCOUNTED.with(|cell| cell.set(uncounted));
        return true;
    }
    let budget = BUDGET.load(Ordering::Relaxed);
    let work = WORK.with(Cell::get);
    if uncounted > 0 && work.is_over(used().saturating_add(uncounted), budget) {
        stop_for_good(work);
    }
    UNCOUNTED.with(|cell| cell.set(0));
    let used = USED
        .fetch_add(uncounted, Ordering::Relaxed)
        .saturating_add(uncounted);
    uncounted < 0 || used <= budget.saturating_add(budget / 2)
}

fn stop_for_good(work: Work) -> ! {
    let mut exhausted = EXHAUSTED.lock().unwrap_or_else(PoisonError::into_inner);
    exhausted.documents |= work == Work::Document;
    exhausted.drawing |= work == Work::Drawing;
    ALARM.notify_all();
    loop {
        exhausted = NEVER.wait(exhausted).unwrap_or_else(PoisonError::into_inner);
    }
}
