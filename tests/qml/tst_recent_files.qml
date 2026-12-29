// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int step
    property var opened
    readonly property Item current: pageStack.currentPage
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property var steps: [
        function() {
            var list = Find.named(current, "recent")
            if (!list || list.count !== 3 || !row(list, 0).missing)
                return false
            Find.same(text(list, 0, "name"), "Old letter.docx", "name of the first file")
            Find.same(text(list, 0, "description"), "File not found", "line of a file that is gone")
            Find.same(text(list, 1, "description"), "Memory card not inserted", "line of a file on a card")
            Find.same(text(list, 2, "name"), "Spring.meeting.pptx", "name of the last file")
            Find.same(Find.named(current, "empty").enabled, false, "hint of an empty list beside files")
            Find.same(Find.named(current, "clear").visible, true, "menu entry to clear the list")
            row(list, 1).clicked(null)
            return true
        },
        function() {
            if (current.failed !== true)
                return false
            Find.same(Find.named(current, "problem").text, "This file is on a memory card that isn't inserted", "problem of a file on a card")
            pageStack.pop()
            return true
        },
        function() {
            var list = Find.named(current, "recent")
            if (!list)
                return false
            Find.same(list.count, 3, "files after one that did not open")
            current.open(window.folder + "budget.xlsx", "budget.xlsx")
            return true
        },
        function() {
            var body = Find.named(current, "body")
            if (!body || !body.item)
                return false
            body.item.moveTo(1, 0, 300)
            opened = body.item.position()
            pageStack.pop()
            return true
        },
        function() {
            var list = Find.named(current, "recent")
            if (!list || list.count !== 4 || row(list, 0).missing)
                return false
            Find.same(text(list, 0, "name"), "budget.xlsx", "name of the newest file")
            Find.same(text(list, 0, "description").indexOf("Sheet Rows, today "), 0, "line of the newest file")
            row(list, 0).clicked(null)
            return true
        },
        function() {
            var body = Find.named(current, "body")
            if (!body || !body.item)
                return false
            var at = body.item.position()
            Find.same(at.page + " " + Math.round(at.y), "1 300", "place after opening the file again")
            Find.same(Find.named(body, "sheets").currentIndex, 1, "sheet named after opening the file again")
            Find.same(Math.round(opened.y), 300, "place the file was left at")
            pageStack.pop()
            return true
        },
        function() {
            var list = Find.named(current, "recent")
            if (!list)
                return false
            Recent.clear()
            return true
        },
        function() {
            var list = Find.named(current, "recent")
            if (list.count > 0)
                return false
            Find.same(Find.named(current, "empty").enabled, true, "hint of an empty list")
            Find.same(Find.named(current, "clear").visible, false, "menu entry to clear an empty list")
            reachedEnd = true
            return true
        }
    ]

    function row(list, at) {
        list.currentIndex = at
        return list.currentItem
    }

    function text(list, at, name) {
        return Find.named(row(list, at), name).text
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/HomePage.qml")

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (window.current && !pageStack.busy && window.steps[window.step]())
                ++window.step
        }
    }
}
