// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

QtObject {
    id: root

    property bool reachedEnd
    readonly property string letter: Qt.resolvedUrl("letter.docx")

    property Document document: Document {
        path: root.letter.replace("file://", "")
        layoutWidth: 400
        onStatusChanged: if (status === "ready") {
            root.same(replaced(), false, "untouched file counts as replaced")
            root.write("another letter")
        }
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + ": \"" + found + "\", not \"" + wanted + "\"")
    }

    function write(text) {
        var request = new XMLHttpRequest()
        request.onreadystatechange = function() {
            if (request.readyState !== XMLHttpRequest.DONE || reachedEnd)
                return
            same(document.replaced(), true, "file with other content counts as replaced")
            reachedEnd = true
        }
        request.open("PUT", letter)
        request.send(text)
    }
}
