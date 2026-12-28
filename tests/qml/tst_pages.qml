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
        var notYet = Find.named(document, "notYet")
        var expected = {
            "a.docx": "Text documents can't be shown yet",
            "a.xlsx": "Spreadsheets can't be shown yet",
            "a.pptx": "Presentations can't be shown yet",
            "a.jpg": "This is not a document office-rs knows"
        }
        for (var name in expected) {
            document.fileName = name
            Find.same(notYet.text, expected[name], "text for " + name)
        }
        reachedEnd = true
    }
}
