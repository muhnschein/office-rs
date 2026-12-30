// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

#[test]
fn host_qml_tests_pass() {
    std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    std::env::set_var("QT_QUICK_BACKEND", "software");
    std::env::set_var("LC_ALL", "fi_FI.UTF-8");
    std::env::set_var("HOME", "/home/someone");
    std::env::set_var("QML_XHR_ALLOW_FILE_WRITE", "1");
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    let data = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_DATA_HOME", data.path());
    let kirjo = data.path().join("io.github.muhnschein/kirjo");
    std::fs::create_dir_all(&kirjo).unwrap();
    std::fs::copy(tests.join("qml/recent.json"), kirjo.join("recent.json")).unwrap();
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
    assert_eq!(std::fs::read_to_string(kirjo.join("recent.json")).unwrap(), "[]");
    let pictures = std::fs::read_dir(kirjo.join("pictures")).unwrap();
    assert_eq!(pictures.count(), 0);
}
