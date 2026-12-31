// SPDX-License-Identifier: LGPL-2.1-or-later
use craft_font_catalog::Catalog;
use std::path::Path;

#[allow(clippy::must_use_candidate)]
pub fn add_fonts(folder: &Path) -> bool {
    let folders = vec![folder.to_owned()];
    let first = wordcraft_fonts::set_app_font_dirs(folders.clone());
    if first {
        Catalog::global().set_app_dirs(folders);
    }
    first
}
