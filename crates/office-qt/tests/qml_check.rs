// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

const CASES: [(&str, &str, bool); 6] = [
    ("tst_calm.qml", "property bool reachedEnd: true", true),
    (
        "tst_reports.qml",
        "property bool reachedEnd: true; Component.onCompleted: console.error(\"x\")",
        false,
    ),
    (
        "tst_throws.qml",
        "property bool reachedEnd: true; Component.onCompleted: undefined.length",
        false,
    ),
    ("tst_unmarked.qml", "property int other", false),
    ("Page.qml", "property int other", true),
    ("Broken.qml", "property int other: }", false),
];

#[test]
fn a_document_with_a_problem_fails_the_check() {
    std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    let folder = tempfile::tempdir().unwrap();
    for (name, body, passes) in CASES {
        let file = folder.path().join(name);
        std::fs::write(&file, format!("import QtQuick 2.6\nItem {{ {body} }}\n")).unwrap();
        let result = office_qt::qml_check(&[file.to_str().unwrap()]);
        assert_eq!(result == 0, passes, "{name}");
    }
    assert_ne!(office_qt::qml_check(&[]), 0, "no files is no pass");
}
