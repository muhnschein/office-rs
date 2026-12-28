use crate::doc::Doc;
use std::ffi::{CStr, c_char};
use std::path::Path;

/// # Safety
/// `path` must be a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spike_open(path: *const c_char) -> *mut Doc {
    let path = unsafe { CStr::from_ptr(path) }.to_string_lossy().into_owned();
    match std::panic::catch_unwind(|| Doc::open(Path::new(&path))) {
        Ok(Ok(d)) => Box::into_raw(Box::new(d)),
        Ok(Err(e)) => {
            eprintln!("officespike error {path}: {e}");
            std::ptr::null_mut()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

/// # Safety
/// `doc` must come from `spike_open` and not be closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spike_pages(doc: *const Doc) -> i32 {
    unsafe { &*doc }.page_count() as i32
}

/// # Safety
/// `doc` must come from `spike_open` and not be closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spike_ratio(doc: *const Doc, page: i32) -> f64 {
    let (w, h) = unsafe { &*doc }.page_size(page.max(0) as usize);
    f64::from(h) / f64::from(w.max(1.0))
}

/// # Safety
/// `doc` must come from `spike_open`; `out` must hold `stride * height` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spike_render(doc: *const Doc, page: i32, width: u32, out: *mut u8, stride: usize, height: u32) {
    let r = unsafe { &*doc }.render(page.max(0) as usize, width);
    let row = (r.width as usize * 4).min(stride);
    for y in 0..r.height.min(height) as usize {
        let from = y * r.width as usize * 4;
        if let Some(src) = r.rgba.get(from..from + row) {
            unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), out.add(y * stride), row) };
        }
    }
}

/// # Safety
/// `doc` must come from `spike_open` and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spike_close(doc: *mut Doc) {
    if !doc.is_null() {
        drop(unsafe { Box::from_raw(doc) });
    }
}
