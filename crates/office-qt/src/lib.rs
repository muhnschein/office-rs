// SPDX-License-Identifier: LGPL-2.1-or-later
#![recursion_limit = "1024"]
#![allow(non_snake_case, clippy::needless_pass_by_value, clippy::useless_transmute)]

mod app;
mod desk;
mod document;
mod files;
mod finder;
mod fingers;
mod formula;
#[allow(unsafe_code)]
pub mod heap;
mod hit_marks;
mod keyboard;
mod locale;
mod page_view;
mod paper;
mod qml_check;
mod recent;
mod slide;
mod start;
mod text;
mod translation;

pub use qml_check::qml_check;
pub use start::run;

use std::ffi::{CStr, CString};

const QML_URI: &CStr = c"Alcedo";

pub fn register_types() {
    qmetaobject::qml_register_singleton_type::<app::App>(QML_URI, 1, 0, c"App");
    qmetaobject::qml_register_singleton_type::<formula::Formula>(QML_URI, 1, 0, c"Formula");
    qmetaobject::qml_register_singleton_type::<files::Files>(QML_URI, 1, 0, c"Files");
    qmetaobject::qml_register_singleton_type::<recent::Recent>(QML_URI, 1, 0, c"Recent");
    qmetaobject::qml_register_type::<document::Document>(QML_URI, 1, 0, c"Document");
    qmetaobject::qml_register_type::<finder::Finder>(QML_URI, 1, 0, c"Finder");
    qmetaobject::qml_register_type::<fingers::Fingers>(QML_URI, 1, 0, c"Fingers");
    qmetaobject::qml_register_type::<hit_marks::HitMarks>(QML_URI, 1, 0, c"HitMarks");
    qmetaobject::qml_register_type::<keyboard::KeyTarget>(QML_URI, 1, 0, c"KeyTarget");
    qmetaobject::qml_register_type::<page_view::PageView>(QML_URI, 1, 0, c"PageView");
}

fn c_string(text: &str) -> CString {
    CString::new(text).unwrap_or_default()
}
