// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

const DONE: &str = "property bool reachedEnd: true;";
const CASES: [(&str, &str, bool); 9] = [
    ("tst_calm.qml", "", true),
    (
        "tst_informs.qml",
        "Component.onCompleted: console.info('x')",
        true,
    ),
    ("tst_warns.qml", "Component.onCompleted: console.warn('x')", false),
    (
        "tst_reports.qml",
        "Component.onCompleted: console.error('x')",
        false,
    ),
    ("tst_throws.qml", "Component.onCompleted: undefined.length", false),
    (
        "tst_throws_later.qml",
        "Timer { interval: 0; running: true; onTriggered: undefined.length }",
        false,
    ),
    ("tst_missing_file.qml", "Loader { source: 'Gone.qml' }", false),
    ("tst_broken.qml", "property int other: }", false),
    ("Page.qml", "", true),
];

fn write(folder: &Path, name: &str, body: &str) -> String {
    let file = folder.join(name);
    std::fs::write(&file, format!("import QtQuick 2.6\nItem {{ {body} }}\n")).unwrap();
    file.to_str().unwrap().to_owned()
}

#[test]
fn a_document_with_a_problem_fails_the_check() {
    std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    for (name, body, passes) in CASES {
        let file = write(folder, name, &format!("{DONE} {body}"));
        assert_eq!(office_qt::qml_check(&[&file]) == 0, passes, "{name}");
    }
    let bad = write(
        folder,
        "tst_bad.qml",
        &format!("{DONE} Component.onCompleted: undefined.length"),
    );
    let good = write(folder, "tst_good.qml", DONE);
    assert_ne!(
        office_qt::qml_check(&[&bad, &good]),
        0,
        "a pass after a failure hides it"
    );
    let late = write(
        folder,
        "tst_late.qml",
        "property bool reachedEnd; Timer { interval: 300; running: true; onTriggered: reachedEnd = true }",
    );
    assert_eq!(
        office_qt::qml_check(&[&late]),
        0,
        "a test that ends later is not waited for"
    );
    assert_ne!(office_qt::qml_check(&[]), 0, "no files is no pass");
}
