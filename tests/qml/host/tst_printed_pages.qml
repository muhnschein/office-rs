// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import Alcedo 1.0

Window {
    id: root

    property bool reachedEnd
    property int act
    property int first
    readonly property bool ready: letter.status === "ready"
    readonly property var acts: [
        function(pages) {
            root.first = pages
            root.same(pages > 0, true, "pages of the letter")
            letter.layoutWidth = 300
        },
        function(pages) {
            root.same(letter.canUndo, true, "text changed before its pages are dropped")
            root.same(pages, 0, "pages right after a change")
            letter.countPages()
        },
        function(pages) {
            root.same(pages > root.first, true, "more pages for a longer text")
            letter.undo()
        },
        function(pages) {
            root.same(pages, 0, "pages right after undoing")
            letter.countPages()
        },
        function(pages) {
            root.same(pages, root.first, "pages as before")
            root.reachedEnd = true
        }
    ]

    onReadyChanged: letter.countPages()

    Document {
        id: letter

        path: Qt.resolvedUrl("../../documents/letter.docx").toString().replace("file://", "")
        layoutWidth: 400
        onCounted: root.acts[root.act++](printedPages)
        onChanged: {
            if (root.act === 1 && !canUndo && pageWidth(0) < 301)
                paste(new Array(200).join("Beans\n"))
        }
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }
}
