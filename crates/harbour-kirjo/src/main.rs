// SPDX-License-Identifier: LGPL-2.1-or-later
#![no_main]
#![allow(unsafe_code)]

use std::os::raw::{c_char, c_int};

#[global_allocator]
static HEAP: office_qt::heap::CountingHeap = office_qt::heap::CountingHeap;

#[repr(align(128))]
struct HybrisTlsGap(#[allow(dead_code)] u8);

thread_local! {
    static HYBRIS_TLS_GAP: HybrisTlsGap = const { HybrisTlsGap(0) };
}

/// # Safety
/// Called by C runtime with process arguments.
#[no_mangle]
pub unsafe extern "C" fn main(count: c_int, arguments: *mut *mut c_char) -> c_int {
    HYBRIS_TLS_GAP.with(|g| {
        std::hint::black_box(std::ptr::from_ref::<HybrisTlsGap>(g));
    });
    // SAFETY: these are the arguments the C runtime passed to `main`.
    unsafe { office_qt::run(count, arguments) }
}
