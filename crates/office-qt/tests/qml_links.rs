// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

const CALL: &str = "Qt.resolvedUrl(\"";

fn qml_files(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(qml_files(&path));
        } else if path.extension().is_some_and(|extension| extension == "qml") {
            files.push(path);
        }
    }
    files
}

#[test]
fn every_resolved_url_names_a_shipped_file() {
    let mut links = 0;
    for file in qml_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qml")) {
        let text = std::fs::read_to_string(&file).unwrap();
        for rest in text.split(CALL).skip(1) {
            let link = rest.split('"').next().unwrap();
            assert!(
                file.with_file_name(link).is_file(),
                "{} names {link}",
                file.display()
            );
            links += 1;
        }
    }
    assert!(links >= 4, "found only {links} links");
}
