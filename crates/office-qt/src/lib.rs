// SPDX-License-Identifier: LGPL-2.1-or-later
#![recursion_limit = "1024"]
#![allow(non_snake_case)]

pub mod app;
mod qml_check;
mod start;
mod translation;

pub use qml_check::qml_check;
pub use start::run;

use std::ffi::{CStr, CString};

const QML_URI: &CStr = c"OfficeRs";

pub fn register_types() {
    qmetaobject::qml_register_singleton_type::<app::App>(QML_URI, 1, 0, c"App");
}

fn c_string(text: &str) -> CString {
    CString::new(text).unwrap_or_default()
}
