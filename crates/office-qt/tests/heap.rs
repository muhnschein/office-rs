// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(unsafe_code, clippy::unwrap_used, clippy::arithmetic_side_effects)]
use office_qt::heap::{self, Exhausted};
use std::alloc::{alloc, dealloc, Layout};
use std::sync::mpsc::channel;
use std::thread;

const MIB: usize = 1024 * 1024;
const COUNTED_MIB: i64 = 1024 * 1024;

#[global_allocator]
static HEAP: heap::CountingHeap = heap::CountingHeap;

fn fits(bytes: usize) -> bool {
    let layout = Layout::from_size_align(bytes, 8).unwrap();
    // SAFETY: no caller asks for a size of zero.
    let at = std::hint::black_box(unsafe { alloc(layout) });
    if !at.is_null() {
        // SAFETY: `at` is not null and came from `alloc` with the same `layout`.
        unsafe { dealloc(at, layout) };
    }
    !at.is_null()
}

fn hoard_until_stopped(limit: fn(), fitting: usize) -> Exhausted {
    let before = heap::exhausted();
    let (tell, told) = channel();
    thread::spawn(move || {
        limit();
        tell.send(fits(fitting)).unwrap();
        let mut hoard: Vec<Vec<u8>> = Vec::new();
        while hoard.len() < 200 {
            hoard.push(vec![1; MIB]);
        }
        tell.send(false).unwrap();
    });
    assert_eq!(told.recv(), Ok(true));
    let after = heap::wait_until_exhausted(before);
    told.try_recv().unwrap_err();
    assert_eq!(heap::exhausted(), after);
    after
}

#[test]
fn drawing_stops_before_documents_and_the_app_lives_on() {
    let before = heap::used();
    let kept: Vec<Vec<u8>> = (0..64).map(|_| Vec::with_capacity(MIB)).collect();
    assert!(heap::used() - before >= 63 * COUNTED_MIB);
    let own = heap::taken_here();
    thread::spawn(move || drop(kept)).join().unwrap();
    assert!(heap::used() - before < COUNTED_MIB);
    assert!((heap::taken_here() - own).abs() < COUNTED_MIB);

    heap::set_budget(100 * MIB as u64);
    assert_eq!(heap::exhausted(), Exhausted::default());
    assert!(heap::has_drawing_room(86 * COUNTED_MIB));
    assert!(!heap::has_drawing_room(88 * COUNTED_MIB));
    assert!(fits(140 * MIB));
    assert!(!fits(160 * MIB));
    assert!(!fits(isize::MAX.unsigned_abs() - 7));
    assert!(fits(140 * MIB));

    let drawing = hoard_until_stopped(heap::limit_drawing_thread, 80 * MIB);
    assert!(drawing.drawing && !drawing.documents);
    assert!(heap::used() > 85 * COUNTED_MIB);
    assert!(heap::used() <= 88 * COUNTED_MIB);
    let both = hoard_until_stopped(heap::limit_document_thread, 8 * MIB);
    assert!(both.drawing && both.documents);
    assert!(heap::used() > 98 * COUNTED_MIB);
    assert!(heap::used() <= 100 * COUNTED_MIB);
    assert!(fits(MIB));
}
