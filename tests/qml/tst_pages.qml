// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0
import "../../qml/pages"

Item {
    id: root

    property bool reachedEnd

    function find(item, name) {
        for (var i = 0; i < item.children.length; ++i) {
            var child = item.children[i]
            var found = child.objectName === name ? child : find(child, name)
            if (found)
                return found
        }
        return null
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is \"" + found + "\", not \"" + wanted + "\"")
    }

    AboutPage { id: about }
    DocumentPage { id: document }

    Component.onCompleted: {
        var version = find(about, "appVersion").text
        same(version.slice(-App.version.length - 1), " " + App.version, "end of the version line")
        var notYet = find(document, "notYet")
        var expected = {
            "a.docx": "office-document-text-not-yet",
            "a.xlsx": "office-document-sheet-not-yet",
            "a.pptx": "office-document-slides-not-yet",
            "a.jpg": "office-document-unknown"
        }
        for (var name in expected) {
            document.fileName = name
            same(notYet.text, expected[name], "text for " + name)
        }
        reachedEnd = true
    }
}
