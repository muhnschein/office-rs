// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Kirjo 1.0

Item {
    id: root

    property bool reachedEnd
    property int step
    property string firstPicture
    readonly property string budget: Qt.resolvedUrl("../../documents/budget.xlsx").toString().replace("file://", "")
    readonly property var steps: [
        function() {
            if (Recent.latest.presence !== "gone")
                return false
            same(list(), "Old letter.docx text gone, Club budget 2027.xlsx sheet card-out, Spring.meeting.pptx slides gone", "files from the last run")
            same(Recent.count + " " + rows.count, "3 2", "files and rows below the latest")
            same(place(Recent.latest), "Why now 0 1 1798455600", "place in the first file")
            same(place(rows.itemAt(1).file), " 2 5 1609459200", "place in the last file")
            same(sheet.recall().page, undefined, "place in a file never opened")
            sheet.remember(1, 20, 40)
            sheet.picture(1, 20, 40, 300)
            return true
        },
        function() {
            if (Recent.count !== 4 || !Recent.latest.picture)
                return false
            same(Recent.latest.fileName, "budget.xlsx", "newest file")
            same(place(Recent.latest).indexOf("Rows 1 2 "), 0, "place in the newest file")
            same(Math.abs(Recent.latest.seen - Date.now() / 1000) < 600, true, "time of the newest file")
            var at = sheet.recall()
            same([at.page, at.x, at.y].join(" "), "1 20 40", "place to go back to")
            firstPicture = Recent.latest.picture
            shot.source = firstPicture
            return true
        },
        function() {
            if (shot.status === Image.Error)
                console.error("FAILED: the picture of a file can't be read")
            if (shot.status !== Image.Ready)
                return false
            same(shot.implicitWidth + " " + shot.implicitHeight, "1080 1080", "size of the picture")
            sheet.picture(1, 0, 0, 300)
            return true
        },
        function() {
            if (Recent.latest.picture === firstPicture)
                return false
            same(chosen(), " 0 false", "nothing selected")
            Recent.toggle(root.budget)
            same(chosen(), "budget.xlsx 1 true", "one selected")
            same(Recent.latest.selected, true, "newest file selected")
            Recent.toggle("/nowhere/Never there.docx")
            Recent.toggle(Recent.pathAt(2))
            same(rows.itemAt(1).file.selected, true, "file below selected")
            same(chosen(), "budget.xlsx, Club budget 2027.xlsx 2 false", "one that is there and one that is not")
            Recent.toggle(root.budget)
            same(chosen(), "Club budget 2027.xlsx 1 false", "one that is not there")
            same(Recent.pathAt(-1) + Recent.pathAt(4), "", "files outside the list")
            Recent.forget(["/run/media/nobody/no-such-card/Club budget 2027.xlsx", "/nowhere/Never there.docx"])
            return true
        },
        function() {
            if (Recent.count !== 3)
                return false
            same(list(), "budget.xlsx sheet here, Old letter.docx text gone, Spring.meeting.pptx slides gone", "files after one was removed")
            same(chosen(), " 0 false", "a removed file is not selected")
            Recent.selectAll()
            same(chosen(), "budget.xlsx, Old letter.docx, Spring.meeting.pptx 3 false", "all selected")
            Recent.unselect()
            same(chosen(), " 0 false", "nothing selected again")
            sheet.remember(0, 0, 7)
            return true
        },
        function() {
            if (place(Recent.latest).indexOf("Budget 0 2 ") !== 0)
                return false
            same(Recent.count, 3, "files after a new place in the first one")
            Recent.forget([root.budget])
            return true
        },
        function() {
            if (Recent.count !== 2)
                return false
            same(list(), "Old letter.docx text gone, Spring.meeting.pptx slides gone", "files after the newest was removed")
            Recent.clear()
            return true
        },
        function() {
            if (Recent.count !== 0)
                return false
            same(rows.count + " " + Recent.latest.path, "0 undefined", "files after clearing the list")
            same(sheet.recall().page, undefined, "place in a file after clearing the list")
            reachedEnd = true
            return false
        }
    ]

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }

    function place(file) {
        return file.place + " " + file.page + " " + file.pages + " " + file.seen
    }

    function chosen() {
        var names = Recent.selectedPaths().map(function(path) { return path.split("/").pop() })
        return names.join(", ") + " " + Recent.selectedCount + " " + Recent.shareable
    }

    function list() {
        var files = [Recent.latest]
        for (var i = 0; i < rows.count; ++i)
            files.push(rows.itemAt(i).file)
        return files.map(function(file) { return file.fileName + " " + file.kind + " " + file.presence }).join(", ")
    }

    Image {
        id: shot
    }
    Repeater {
        id: rows

        model: Recent

        Item {
            readonly property var file: model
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
