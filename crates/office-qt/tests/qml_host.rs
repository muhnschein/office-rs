// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn copy_files(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, to.join(path.file_name().unwrap())).unwrap();
        }
    }
}

#[test]
fn host_qml_tests_pass() {
    std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    std::env::set_var("QT_QUICK_BACKEND", "software");
    std::env::set_var("LC_ALL", "fi_FI.UTF-8");
    std::env::set_var("HOME", "/home/someone");
    std::env::set_var("QML_XHR_ALLOW_FILE_WRITE", "1");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_DATA_HOME", data.path());
    let alcedo = data.path().join("io.github.muhnschein/alcedo");
    std::fs::create_dir_all(&alcedo).unwrap();
    std::fs::copy(root.join("tests/qml/recent.json"), alcedo.join("recent.json")).unwrap();
    let copy = tempfile::tempdir().unwrap();
    let documents = copy.path().join("tests/documents");
    copy_files(&root.join("tests/documents"), &documents);
    let closed = documents.join("closed.xlsx");
    std::fs::copy(documents.join("budget.xlsx"), &closed).unwrap();
    std::fs::set_permissions(&closed, Permissions::from_mode(0o444)).unwrap();
    let folder = copy.path().join("tests/qml/host");
    copy_files(&root.join("tests/qml/host"), &folder);
    copy_files(&root.join("qml/document"), &copy.path().join("qml/document"));
    copy_files(&root.join("qml/home"), &copy.path().join("qml/home"));
    let scratch = copy.path().join("alone");
    std::fs::create_dir(&scratch).unwrap();
    for file in ["documents/letter.docx", "qml/host/alone/tst_replaced.qml"] {
        let name = Path::new(file).file_name().unwrap();
        std::fs::copy(root.join("tests").join(file), scratch.join(name)).unwrap();
    }
    let files: Vec<String> = [folder, scratch]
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
    test_keyboard::register_keyboard();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    assert_eq!(office_qt::qml_check(&files), 0);
    assert_eq!(std::fs::read_to_string(alcedo.join("recent.json")).unwrap(), "[]");
    let pictures = std::fs::read_dir(alcedo.join("pictures")).unwrap();
    assert_eq!(pictures.count(), 0);
}
