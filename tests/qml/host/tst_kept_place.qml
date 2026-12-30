// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import Kirjo 1.0

Window {
    id: root

    property bool reachedEnd
    property int first

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }

    function look() {
        if (wide.status !== "ready" || reachedEnd)
            return
        if (first === 0) {
            first = wide.revision
            wide.keep(0, 0, 300)
            same(wide.kept().page, undefined, "place kept without a new width")
            wide.layoutWidth = 60
            wide.keep(0, 0, 300)
            same(wide.kept().page, 0, "place while the text is laid out anew")
        } else if (wide.revision > first) {
            same(wide.pageWidth(0) > wide.layoutWidth + 1, true, "text wider than the screen")
            same(wide.kept().page, 0, "place after the text was laid out anew")
            same(wide.kept().page, undefined, "place kept once the new layout is there")
            reachedEnd = true
        }
    }

    visible: true

    Document {
        id: wide

        path: Qt.resolvedUrl("../../documents/objects.docx").toString().replace("file://", "")
        layoutWidth: 400
    }
    Timer {
        interval: 10
        repeat: true
        running: !root.reachedEnd
        onTriggered: root.look()
    }
}
