// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[test]
fn a_test_that_never_reaches_its_end_fails_the_check() {
    std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    std::env::set_var("OFFICE_QML_CHECK_SECONDS", "1");
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("tst_unmarked.qml");
    std::fs::write(&file, "import QtQuick 2.6\nItem { property bool reachedEnd }\n").unwrap();
    assert_ne!(office_qt::qml_check(&[file.to_str().unwrap()]), 0);
}
