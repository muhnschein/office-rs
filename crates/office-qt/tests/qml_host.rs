// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

#[test]
fn host_qml_tests_pass() {
    std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    std::env::set_var("QT_QUICK_BACKEND", "software");
    std::env::set_var("LC_ALL", "fi_FI.UTF-8");
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/qml");
    let data = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_DATA_HOME", data.path());
    let kirjo = data.path().join("io.github.muhnschein/kirjo");
    std::fs::create_dir_all(&kirjo).unwrap();
    std::fs::copy(tests.join("recent.json"), kirjo.join("recent.json")).unwrap();
    let folder = tests.join("host");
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
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    assert_eq!(office_qt::qml_check(&files), 0);
    assert_eq!(std::fs::read_to_string(kirjo.join("recent.json")).unwrap(), "[]");
    let pictures = std::fs::read_dir(kirjo.join("pictures")).unwrap();
    assert_eq!(pictures.count(), 0);
}
