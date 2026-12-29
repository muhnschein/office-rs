// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import OfficeRs 1.0
import "../../../qml/document"

QtObject {
    id: root

    property bool reachedEnd
    property int left: 5
    readonly property string folder: Qt.resolvedUrl("../../documents/").toString().replace("file://", "")

    property Document letter: Document {
        property real firstHeight

        path: root.folder + "letter.docx"
        layoutWidth: 400
        onRevisionChanged: {
            if (revision === 1) {
                root.same(kind, "text", "kind of a letter")
                root.same(pageCount, 1, "pages of a letter")
                root.same(pageWidth(0), 400, "width of a letter")
                root.same(place(0, 40, 40, 40, 40).text, "The", "first word")
                root.same(place(0, 40, 40, 40, 40).areas.length, 1, "areas of one word")
                root.same(place(1, 40, 40, 40, 40).text, undefined, "word on a page that is not there")
                firstHeight = pageHeight(0)
                layoutWidth = 200
            } else if (revision === 2) {
                root.same(pageWidth(0), 200, "width of a narrow letter")
                root.same(pageHeight(0) > firstHeight, true, "narrow letter is longer")
                root.done()
            }
        }
    }
    property Paper paper: Paper {
        document: root.letter
        zoom: 1
        onFullHeightChanged: {
            if (root.letter.revision === 2 && fullHeight === Math.ceil(root.letter.pageHeight(0)))
                root.done()
        }
    }
    property Document talk: Document {
        path: root.folder + "talk.pptx"
        layoutWidth: 400
        onStatusChanged: if (status === "ready") {
            root.same(kind + pageCount, "slides3", "slides")
            root.done()
        }
    }
    property Document values: Document {
        path: root.folder + "budget.ods"
        layoutWidth: 400
        onStatusChanged: if (status === "ready") {
            root.same(note, "values-only", "note on an ods")
            root.same(root.talk.note, "", "note on slides")
            root.done()
        }
    }
    property Document locked: Document {
        path: root.folder + "locked.docx"
        layoutWidth: 400
        onStatusChanged: if (status === "failed") {
            root.same(problem, "locked", "problem of a locked letter")
            root.done()
        }
    }
    property Document missing: Document {
        path: root.folder + "missing.pptx"
        layoutWidth: 400
        onStatusChanged: if (status === "failed") {
            root.same(problem, "unreadable", "problem of a missing file")
            root.same(pageCount, 0, "pages of a missing file")
            root.done()
        }
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }

    function done() {
        if (--left === 0)
            reachedEnd = true
    }
}
