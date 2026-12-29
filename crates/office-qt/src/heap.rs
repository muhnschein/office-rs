// SPDX-License-Identifier: LGPL-2.1-or-later
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};

const BATCH: i64 = 64 * 1024;

static USED: AtomicI64 = AtomicI64::new(0);
static BUDGET: AtomicI64 = AtomicI64::new(i64::MAX / 2);
static EXHAUSTED: Mutex<bool> = Mutex::new(false);
static ALARM: Condvar = Condvar::new();
static NEVER: Condvar = Condvar::new();

thread_local! {
    static UNCOUNTED: Cell<i64> = const { Cell::new(0) };
    static LIMITED: Cell<bool> = const { Cell::new(false) };
}

pub struct CountingHeap;

unsafe impl GlobalAlloc for CountingHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        counted(size(layout.size()), || System.alloc(layout))
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        counted(size(layout.size()), || System.alloc_zeroed(layout))
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        count(-size(layout.size()));
        System.dealloc(at, layout);
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, new: usize) -> *mut u8 {
        counted(size(new) - size(layout.size()), || {
            System.realloc(at, layout, new)
        })
    }
}

pub fn limit_this_thread() {
    LIMITED.with(|limited| limited.set(true));
}

pub fn set_budget(bytes: u64) {
    let bytes = i64::try_from(bytes).unwrap_or(i64::MAX);
    BUDGET.store(bytes.min(i64::MAX / 2), Ordering::Relaxed);
}

pub fn used() -> i64 {
    USED.load(Ordering::Relaxed)
}

pub fn has_room(bytes: i64) -> bool {
    used().saturating_add(bytes) <= BUDGET.load(Ordering::Relaxed)
}

pub fn is_exhausted() -> bool {
    *EXHAUSTED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn wait_until_exhausted() {
    let mut exhausted = EXHAUSTED.lock().unwrap_or_else(PoisonError::into_inner);
    while !*exhausted {
        exhausted = ALARM.wait(exhausted).unwrap_or_else(PoisonError::into_inner);
    }
}

fn size(bytes: usize) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX / 4)
}

fn counted(change: i64, allocate: impl FnOnce() -> *mut u8) -> *mut u8 {
    let at = if count(change) {
        allocate()
    } else {
        std::ptr::null_mut()
    };
    if at.is_null() {
        count(-change);
    }
    at
}

fn count(change: i64) -> bool {
    let uncounted = UNCOUNTED.with(Cell::get) + change;
    if uncounted.abs() < BATCH {
        UNCOUNTED.with(|cell| cell.set(uncounted));
        return true;
    }
    let budget = BUDGET.load(Ordering::Relaxed);
    if uncounted > 0 && used() + uncounted > budget && LIMITED.with(Cell::get) {
        stop_for_good();
    }
    UNCOUNTED.with(|cell| cell.set(0));
    let used = USED.fetch_add(uncounted, Ordering::Relaxed) + uncounted;
    uncounted < 0 || used <= budget + budget / 2
}

fn stop_for_good() -> ! {
    let mut exhausted = EXHAUSTED.lock().unwrap_or_else(PoisonError::into_inner);
    *exhausted = true;
    ALARM.notify_all();
    loop {
        exhausted = NEVER.wait(exhausted).unwrap_or_else(PoisonError::into_inner);
    }
}
