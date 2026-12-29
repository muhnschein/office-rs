// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd

    AboutPage { id: about }
    DocumentPage { id: document }

    Component.onCompleted: {
        Find.same(Find.named(about, "appVersion").text, "office-rs " + App.version, "version line")
        var expected = {
            "unknown": "This is not a document office-rs knows",
            "not-yet": "Presentations from LibreOffice can't be opened yet",
            "empty": "This file is empty",
            "too-old": "This file is from an Office version older than 1997",
            "unreadable": "This file can't be read",
            "too-large": "This file is too large for this phone",
            "locked": "Documents with a password can't be opened yet",
            "memory": "This document needs more memory than this phone has",
            "damaged": "This document can't be opened"
        }
        for (var name in expected) {
            Find.same(document.problem(name), expected[name], "text for " + name)
            Find.same(document.hint(name).length > 0, true, "hint for " + name)
        }
        Find.same(document.hint("locked"), "Save it without a password to open it here", "hint for a locked document")
        Find.same(document.hint("memory"), "Close office-rs before you open another document", "hint for memory")
        reachedEnd = true
    }
}
