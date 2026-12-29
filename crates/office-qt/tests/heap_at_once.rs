// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used)]
use office_qt::heap::{self, Exhausted};
use std::sync::mpsc::channel;
use std::thread;

const MIB: usize = 1024 * 1024;

#[global_allocator]
static HEAP: heap::CountingHeap = heap::CountingHeap;

#[test]
fn a_refused_request_leaves_its_room_to_the_app() {
    heap::set_budget(100 * MIB as u64);
    let (tell, told) = channel();
    thread::spawn(move || {
        heap::limit_document_thread();
        let huge: Vec<u8> = Vec::with_capacity(400 * MIB);
        tell.send(huge.capacity()).unwrap();
    });
    heap::wait_until_exhausted(Exhausted::default());
    assert!(told.try_recv().is_err());
    assert!(heap::used() < MIB as i64);
    let mut kept: Vec<u8> = Vec::new();
    assert!(kept.try_reserve_exact(140 * MIB).is_ok());
}
