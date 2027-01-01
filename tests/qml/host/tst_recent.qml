// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import Alcedo 1.0

Window {
    id: root

    property bool reachedEnd
    property int step
    property string firstPicture
    property var counts: []
    readonly property string budget: Qt.resolvedUrl("../../documents/budget.xlsx").toString().replace("file://", "")
    readonly property var steps: [
        function() {
            if (Recent.latest.presence !== "gone")
                return false
            same(list(), "Old letter.docx text gone, Club budget 2027.xlsx sheet card-out, Spring.meeting.pptx slides gone", "files from the last run")
            same(Recent.count + " " + rows.count, "3 2", "files and rows below the latest")
            same(place(Recent.latest), "Why now 0 1 1798455600", "place in the first file")
            same(place(rows.itemAt(1).file), " 2 5 1609459200", "place in the last file")
            same(folder(Recent.latest), "nowhere false", "folder of the first file")
            same(folder(rows.itemAt(0).file), " true", "folder of a file on a card")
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
            sheet.picture(1, 0, 0, NaN)
            return true
        },
        function() {
            if (Recent.latest.picture === firstPicture)
                return false
            shot.source = Recent.latest.picture
            return true
        },
        function() {
            if (shot.status !== Image.Ready || !canvas.available)
                return false
            same(canvas.isWhite(), true, "the last picture asked for is the one kept")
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
            Recent.forget(["/nowhere/Old letter.docx", "/nowhere/Spring.meeting.pptx", "/nowhere/Never there.docx"])
            return true
        },
        function() {
            if (Recent.count !== 2)
                return false
            same(counts.join(" "), "2 1", "rows left after each removal")
            same(list(), "budget.xlsx sheet here, Club budget 2027.xlsx sheet card-out", "files after two were removed")
            same(chosen(), "Club budget 2027.xlsx 1 false", "a file that stays is still selected")
            Recent.selectAll()
            same(chosen(), "budget.xlsx, Club budget 2027.xlsx 2 false", "all selected")
            Recent.forget([root.budget])
            return true
        },
        function() {
            if (Recent.count !== 1)
                return false
            same(list(), "Club budget 2027.xlsx sheet card-out", "files after the newest was removed")
            same(chosen(), "Club budget 2027.xlsx 1 false", "a removed file is not selected")
            Recent.unselect()
            same(chosen(), " 0 false", "nothing selected again")
            sheet.remember(0, 0, 7)
            return true
        },
        function() {
            if (place(Recent.latest).indexOf("Budget 0 2 ") !== 0)
                return false
            same(Recent.latest.picture + Recent.count, "2", "picture of a file that was removed, and files")
            sheet.picture(0, 0, 0, 300)
            Recent.clear()
            sheet.remember(1, 0, 7)
            letter.remember(0, 0, 0)
            letter.picture(0, 0, 0, 300)
            return true
        },
        function() {
            if (!Recent.latest.picture)
                return false
            same(list(), "letter.docx text here, budget.xlsx sheet here", "files opened after clearing the list")
            same(rows.itemAt(0).file.picture, "", "picture asked for before the list was cleared")
            Recent.clear()
            return true
        },
        function() {
            if (Recent.count !== 0)
                return false
            same(rows.count + " " + Recent.latest.path, "0 undefined", "files after clearing the list")
            same(sheet.recall().page, undefined, "place in a file after clearing the list")
            sheet.remember(0, 0, 0)
            return true
        },
        function() {
            if (Recent.count !== 1)
                return false
            same(Recent.latest.place, "Budget", "sheet named before the change")
            sheet.changeCell(0, "B3", "1")
            return true
        },
        function() {
            if (sheet.working)
                return false
            same(sheet.unsaved, true, "file with a new number unsaved")
            sheet.remember(1, 0, 0)
            return true
        },
        function() {
            if (Recent.latest.page !== 1)
                return false
            same(Recent.latest.place, "Rows", "sheet in sight while there are unsaved changes")
            sheet.changeSheets(1, "rename", "Secret")
            return true
        },
        function() {
            if (sheet.working)
                return false
            same(sheet.pageName(1), "Secret", "new name of the sheet")
            sheet.remember(1, 0, 9)
            return true
        },
        function() {
            var at = sheet.recall()
            if (at.y !== 9)
                return false
            same(Recent.latest.place + Recent.latest.page, "1", "place while the new name is not saved")
            sheet.changeSheets(0, "add", "")
            return true
        },
        function() {
            if (sheet.working)
                return false
            same(sheet.pageName(2), "Secret", "sheet moved by a new one")
            sheet.remember(2, 0, 11)
            return true
        },
        function() {
            if (Recent.latest.page !== 2)
                return false
            same(Recent.latest.place + sheet.recall().page + " " + sheet.recall().y, "2 11", "place of a moved sheet")
            sheet.remember(1, 0, 13)
            sheet.changeCell(1, "A1", "1")
            return true
        },
        function() {
            if (sheet.working)
                return false
            same(Recent.latest.place + sheet.recall().page + " " + sheet.recall().y, "1 13", "place in a sheet not yet saved")
            sheet.remember(0, 0, 0)
            return true
        },
        function() {
            if (Recent.latest.page !== 0)
                return false
            same(Recent.latest.place, "Budget", "a sheet with its saved name beside ones not yet saved")
            sheet.undo()
            sheet.undo()
            sheet.undo()
            sheet.undo()
            return true
        },
        function() {
            if (sheet.unsaved)
                return false
            sheet.remember(1, 0, 0)
            return true
        },
        function() {
            if (Recent.latest.place !== "Rows")
                return false
            Recent.clear()
            reachedEnd = true
            return true
        }
    ]

    function folder(file) {
        return file.folders.join("/") + " " + file.onCard
    }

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

    visible: true
    width: 40
    height: 40
    Component.onCompleted: Recent.rowsRemoved.connect(function() { counts.push(Recent.rowCount()) })

    Image {
        id: shot
    }
    Canvas {
        id: canvas

        function isWhite() {
            var context = getContext("2d")
            context.drawImage(shot, 0, 0, 9, 9)
            var pixels = context.getImageData(0, 0, 9, 9).data
            var parts = 0
            for (var i = 0; i < pixels.length; ++i)
                parts += pixels[i]
            return pixels.length > 0 && parts === 255 * pixels.length
        }

        width: 9
        height: 9
        renderTarget: Canvas.Image
        renderStrategy: Canvas.Immediate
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
    Document {
        id: letter

        path: Qt.resolvedUrl("../../documents/letter.docx").toString().replace("file://", "")
        layoutWidth: 400
    }
    Timer {
        interval: 10
        repeat: true
        running: sheet.status === "ready" && letter.status === "ready" && !root.reachedEnd
        onTriggered: if (root.steps[root.step]()) ++root.step
    }
}
