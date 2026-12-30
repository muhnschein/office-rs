// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used)]
use office_qt::heap;
use std::alloc::{alloc, dealloc, Layout};
use std::sync::mpsc::channel;
use std::thread;

const MIB: usize = 1024 * 1024;

#[global_allocator]
static HEAP: heap::CountingHeap = heap::CountingHeap;

fn fits(bytes: usize) -> bool {
    let layout = Layout::from_size_align(bytes, 8).unwrap();
    let at = std::hint::black_box(unsafe { alloc(layout) });
    if !at.is_null() {
        unsafe { dealloc(at, layout) };
    }
    !at.is_null()
}

#[test]
fn only_a_document_thread_stops_at_the_budget_and_the_app_lives_on() {
    let before = heap::used();
    let kept: Vec<Vec<u8>> = (0..64).map(|_| Vec::with_capacity(MIB)).collect();
    assert!(heap::used() - before >= 63 * MIB as i64);
    drop(kept);
    assert!(heap::used() - before < MIB as i64);

    heap::set_budget(100 * MIB as u64);
    assert!(!heap::is_exhausted());
    assert!(heap::has_room(90 * MIB as i64));
    assert!(!heap::has_room(101 * MIB as i64));
    assert!(fits(140 * MIB));
    assert!(!fits(160 * MIB));
    assert!(fits(140 * MIB));

    let (tell, told) = channel();
    thread::spawn(move || {
        heap::limit_this_thread();
        tell.send(fits(90 * MIB)).unwrap();
        let mut hoard: Vec<Vec<u8>> = Vec::new();
        while hoard.len() < 200 {
            hoard.push(vec![1; MIB]);
        }
        tell.send(false).unwrap();
    });
    assert_eq!(told.recv(), Ok(true));
    heap::wait_until_exhausted();
    assert!(heap::is_exhausted());
    assert!(told.try_recv().is_err());
    assert!(heap::used() > 98 * MIB as i64);
    assert!(heap::used() <= 100 * MIB as i64);
    assert!(fits(MIB));
}
