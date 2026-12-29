// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn copy_files(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, to.join(path.file_name().unwrap())).unwrap();
    }
}

#[test]
fn host_qml_tests_pass() {
    std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    std::env::set_var("QT_QUICK_BACKEND", "software");
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    let copy = tempfile::tempdir().unwrap();
    let documents = copy.path().join("documents");
    copy_files(&tests.join("documents"), &documents);
    let closed = documents.join("closed.xlsx");
    std::fs::copy(documents.join("budget.xlsx"), &closed).unwrap();
    std::fs::set_permissions(&closed, Permissions::from_mode(0o444)).unwrap();
    let folder = copy.path().join("qml/host");
    copy_files(&tests.join("qml/host"), &folder);
    let files: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| {
            entry
                .unwrap()
                .path()
                .canonicalize()
                .unwrap()
                .display()
                .to_string()
        })
        .filter(|path| path.contains("/tst_"))
        .collect();
    assert!(!files.is_empty());
    test_keyboard::register_keyboard();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    assert_eq!(office_qt::qml_check(&files), 0);
}
