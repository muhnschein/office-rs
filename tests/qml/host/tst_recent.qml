// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Kirjo 1.0

Item {
    id: root

    property bool reachedEnd
    property int step
    readonly property string budget: Qt.resolvedUrl("../../documents/budget.xlsx").toString().replace("file://", "")
    readonly property var steps: [
        function() {
            if (row(0).seenPresence !== "gone")
                return false
            same(list(), "Old letter.docx text gone, Club budget 2027.xlsx sheet card-out, Spring.meeting.pptx slides gone", "files from the last run")
            same(row(0).shown, "Why now 0 1 1798455600", "place in the first file")
            same(row(2).shown, " 2 5 1609459200", "place in the last file")
            same(sheet.recall().page, undefined, "place in a file never opened")
            sheet.remember(1, 20, 40)
            return true
        },
        function() {
            if (rows.count !== 4)
                return false
            same(row(0).seenName, "budget.xlsx", "newest file")
            same(row(0).shown.indexOf("Rows 1 2 "), 0, "place in the newest file")
            same(Math.abs(row(0).seenAt - Date.now() / 1000) < 600, true, "time of the newest file")
            var at = sheet.recall()
            same([at.page, at.x, at.y].join(" "), "1 20 40", "place to go back to")
            Recent.forget("/nowhere/Old letter.docx")
            Recent.forget("/nowhere/Never there.docx")
            return true
        },
        function() {
            if (rows.count !== 3)
                return false
            same(list(), "budget.xlsx sheet here, Club budget 2027.xlsx sheet card-out, Spring.meeting.pptx slides gone", "files after one was removed")
            sheet.remember(0, 0, 7)
            return true
        },
        function() {
            if (row(0).shown.indexOf("Budget 0 2 ") !== 0)
                return false
            same(rows.count, 3, "files after a new place in the first one")
            Recent.clear()
            return true
        },
        function() {
            if (rows.count !== 0)
                return false
            same(sheet.recall().page, undefined, "place in a file after clearing the list")
            reachedEnd = true
            return false
        }
    ]

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }

    function row(at) {
        return rows.itemAt(at)
    }

    function list() {
        var names = []
        for (var i = 0; i < rows.count; ++i)
            names.push(row(i).seenName + " " + row(i).seenKind + " " + row(i).seenPresence)
        return names.join(", ")
    }

    Repeater {
        id: rows

        model: Recent

        Item {
            readonly property string seenName: fileName
            readonly property string seenKind: kind
            readonly property string seenPresence: presence
            readonly property real seenAt: seen
            readonly property string shown: place + " " + page + " " + pages + " " + seen
        }
    }
    Document {
        id: sheet

        path: root.budget
        layoutWidth: 400
        onStatusChanged: if (status === "ready") Recent.check()
    }
    Timer {
        interval: 10
        repeat: true
        running: sheet.status === "ready" && !root.reachedEnd
        onTriggered: if (root.steps[root.step]()) ++root.step
    }
}
