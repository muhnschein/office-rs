// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use office_core::recent::{to_json, RecentFile, Stamp};
use std::path::Path;

const PAGE: &str = r#"
import QtQuick 2.6
import QtQuick.Window 2.2
import Alcedo 1.0

Window {
    id: root

    property bool reachedEnd

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }

    function state(file) {
        return file.fileName + " " + file.presence + " " + (file.picture !== "")
    }

    function look() {
        same(state(Recent.latest), "same.docx here true", "file as it was opened")
        same(state(rows.itemAt(0).file), "replaced.docx changed false", "file replaced since")
        same(Recent.shareable, false, "sharing with a replaced file")
        Recent.toggle(Recent.pathAt(1))
        same(Recent.shareable, true, "sharing without it")
        same(Recent.forget([Recent.pathAt(0)]), false, "removal that can't be saved")
        later.start()
    }

    visible: true
    Component.onCompleted: {
        Recent.checked.connect(look)
        same(state(Recent.latest), "same.docx here true", "file before a look at the disk")
        Recent.selectAll()
        Recent.check()
    }

    Timer {
        id: later

        interval: 0
        onTriggered: {
            root.same(Recent.count, 2, "files after that")
            root.same(Recent.clear(), true, "clearing the list")
            root.reachedEnd = true
        }
    }
    Repeater {
        id: rows

        model: Recent

        Item {
            readonly property var file: model
        }
    }
}
"#;

#[test]
fn a_replaced_file_and_a_failed_removal_are_told() {
    std::env::set_var("QT_QPA_PLATFORM", "offscreen");
    std::env::set_var("QT_QUICK_BACKEND", "software");
    let data = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_DATA_HOME", data.path());
    let alcedo = data.path().join("io.github.muhnschein/alcedo");
    std::fs::create_dir_all(alcedo.join("recent.json.new")).unwrap();
    let opened = |name: &str, picture: u64| {
        let path = data.path().join(name);
        std::fs::write(&path, "public").unwrap();
        RecentFile {
            path: path.display().to_string(),
            picture,
            stamp: Some(Stamp::of(&std::fs::metadata(&path).unwrap())),
            ..RecentFile::default()
        }
    };
    let list = to_json(&[opened("same.docx", 1), opened("replaced.docx", 2)]);
    std::fs::write(alcedo.join("recent.json"), list).unwrap();
    std::fs::write(data.path().join("replaced.docx"), "confidential").unwrap();
    let page = data.path().join("tst_recent_changes.qml");
    std::fs::write(&page, PAGE).unwrap();
    let page: &Path = &page;
    assert_eq!(office_qt::qml_check(&[&page.display().to_string()]), 0);
    assert!(!alcedo.join("recent.json").exists());
}
