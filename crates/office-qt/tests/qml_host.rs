// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

#[test]
fn host_qml_tests_pass() {
    std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    std::env::set_var("QT_QUICK_BACKEND", "software");
    std::env::set_var("HOME", "/home/someone");
    std::env::set_var("QML_XHR_ALLOW_FILE_WRITE", "1");
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    let scratch = tempfile::tempdir().unwrap();
    for file in ["documents/letter.docx", "qml/host/alone/tst_replaced.qml"] {
        let name = Path::new(file).file_name().unwrap();
        std::fs::copy(tests.join(file), scratch.path().join(name)).unwrap();
    }
    let folder = tests.join("qml/host");
    let files: Vec<String> = [folder.as_path(), scratch.path()]
        .iter()
        .flat_map(|folder| std::fs::read_dir(folder).unwrap())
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
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    assert_eq!(office_qt::qml_check(&files), 0);
}
