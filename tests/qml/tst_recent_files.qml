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
            if (!grid() || grid().count !== 2 || Recent.latest.presence !== "gone")
                return false
            Find.same(text(latest(), "name"), "Old letter.docx", "name of the latest file")
            Find.same(text(latest(), "description"), "File not found", "line of a file that is gone")
            Find.same(text(tile(0), "name"), "Club budget 2027.xlsx", "name of the first file in the grid")
            Find.same(text(tile(0), "description"), "Card not inserted", "line of a file on a card")
            Find.same(text(tile(1), "name"), "Spring.meeting.pptx", "name of the last file")
            Find.same(Find.named(tile(0), "largeSign").visible, true, "sign of a file without a picture")
            Find.same(title(), "Kirjo", "title")
            Find.same(Find.named(current, "empty").enabled, false, "hint of an empty list beside files")
            Find.same(Find.named(current, "clear").wanted, true, "menu entry to clear the list")
            tile(0).clicked(null)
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
            if (!grid())
                return false
            Find.same(Recent.count, 3, "files after one that did not open")
            current.open(window.folder + "budget.xlsx", "budget.xlsx")
            return true
        },
        function() {
            if (!body())
                return false
            body().moveTo(1, 0, 300)
            opened = body().position()
            pageStack.pop()
            return true
        },
        function() {
            if (!grid() || Recent.count !== 4 || !shownPicture(latest()))
                return false
            Find.same(text(latest(), "name"), "budget.xlsx", "name of the newest file")
            Find.same(text(latest(), "description").indexOf("Continue at sheet “Rows”, today "), 0, "line of the newest file")
            latest().clicked(null)
            return true
        },
        function() {
            if (!body())
                return false
            var at = body().position()
            Find.same(at.page + " " + Math.round(at.y), "1 300", "place after opening the file again")
            Find.same(Find.named(current, "sheets").currentIndex, 1, "sheet named after opening the file again")
            Find.same(Math.round(opened.y), 300, "place the file was left at")
            pageStack.pop()
            return true
        },
        function() {
            if (!grid())
                return false
            current.open(window.folder + "talk.pptx", "talk.pptx")
            return true
        },
        function() {
            if (!body())
                return false
            pageStack.pop()
            return true
        },
        function() {
            if (!grid() || Recent.count !== 5 || !shownPicture(tile(0)))
                return false
            Find.same(text(latest(), "description").indexOf("Continue at slide 1, today "), 0, "line of a talk")
            Find.same(text(tile(0), "name"), "budget.xlsx", "name of the file before")
            Find.same(Find.named(tile(0), "largeSign").visible, false, "large sign over a picture")
            Find.same(Find.named(tile(0), "smallSign").visible, true, "small sign on a picture")
            drag().begin(tile(0), 1, 5, 5)
            Find.same(title(), "1 selected", "title after holding a file")
            Find.same(shares(), true, "share button for a file that is there")
            var over = latest().mapToItem(tile(0), 9, 9)
            drag().move(tile(0), over.x, over.y)
            Find.same(Recent.selectedPaths().map(nameOf).join(" "), "talk.pptx budget.xlsx", "files after dragging up")
            over = tile(1).mapToItem(tile(0), 9, 9)
            drag().move(tile(0), over.x, over.y)
            Find.same(Recent.selectedPaths().map(nameOf).join(" "), "budget.xlsx Old letter.docx", "files after dragging on")
            Find.same(shares(), false, "share button with a file that is gone")
            drag().letGo(tile(0))
            tile(1).clicked(null)
            tile(0).clicked(null)
            Find.same(title(), "Kirjo", "title with nothing selected")
            latest().clicked(null)
            return true
        },
        function() {
            if (!body())
                return false
            pageStack.pop()
            return true
        },
        function() {
            if (!grid())
                return false
            drag().begin(latest(), 0, 5, 5)
            drag().letGo(latest())
            tile(0).clicked(null)
            Find.same(Recent.selectedCount, 2, "selected files after holding one and tapping one")
            Find.named(current, "more").clicked(null)
            return true
        },
        function() {
            var row = Find.named(current, "remove")
            if (!row)
                return false
            Find.same(current.title, "2 selected", "title of the page with more actions")
            row.clicked(null)
            return true
        },
        function() {
            if (!grid() || !remorse())
                return false
            Find.same(remorse().text, "Removed 2 files from the list", "text before files are removed")
            Find.same(Recent.selectedCount + " " + Recent.count, "0 5", "files before they are removed")
            remorse().trigger()
            return true
        },
        function() {
            if (Recent.count !== 3)
                return false
            Find.same(text(latest(), "name"), "Old letter.docx", "latest file after two were removed")
            current.allowedOrientations = Orientation.Landscape
            return true
        },
        function() {
            var half = latest()
            if (current.orientation !== Orientation.Landscape || !half || half.width > current.width / 2)
                return false
            var right = grid()
            Find.same(right.x, half.width, "start of the right half")
            Find.same(right.y + " " + right.height, half.y + " " + half.height, "top and height of both halves")
            Find.same(half.y + half.height, current.height, "end of the left half")
            Find.same(right.columns, 3, "files in a row")
            Find.same(right.indexAt(right.cellWidth * 1.5, tile(1).y + 5), 1, "second file in the row")
            drag().begin(tile(0), 1, 5, 5)
            var over = half.mapToItem(tile(0), 9, 9)
            drag().move(tile(0), over.x, over.y)
            Find.same(Recent.selectedCount, 2, "files after dragging to the left half")
            drag().letGo(tile(0))
            return true
        },
        function() {
            var panel = Find.named(current, "stop")
            if (panel.mapToItem(current, 0, panel.height).y > current.height + 0.5)
                return false
            var half = latest()
            Find.same(Math.round(half.mapToItem(current, 0, half.height).y), Math.round(panel.mapToItem(current, 0, 0).y), "end of the left half above the bar")
            panel.clicked(null)
            Find.same(Recent.selectedCount, 0, "files after stopping")
            Recent.clear()
            return true
        },
        function() {
            if (Recent.count > 0)
                return false
            Find.same(Find.named(current, "empty").enabled, true, "hint of an empty list")
            Find.same(Find.named(current, "clear").wanted, false, "menu entry to clear an empty list")
            Find.same(latest(), null, "latest file of an empty list")
            reachedEnd = true
            return true
        }
    ]

    function grid() {
        return Find.named(current, "recent")
    }

    function latest() {
        var item = Find.named(current, "latest")
        return item && item.visible ? item : null
    }

    function tile(at) {
        grid().currentIndex = at
        return grid().currentItem
    }

    function body() {
        var loader = Find.named(current, "body")
        return loader && loader.item
    }

    function drag() {
        return Find.named(current, "drag")
    }

    function shares() {
        return Find.named(current, "share").visible
    }

    function shownPicture(item) {
        return Find.named(item, "picture").status === Image.Ready
    }

    function title() {
        return Find.named(current, "title").title
    }

    function nameOf(path) {
        return path.split("/").pop()
    }

    function text(item, name) {
        var label = Find.named(item, name)
        return label.whole || label.text
    }

    function remorse() {
        for (var i = 0; i < current.children.length; ++i) {
            if (current.children[i].trigger && current.children[i].active)
                return current.children[i]
        }
        return null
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
