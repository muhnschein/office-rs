// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../../qml/document"
import "../../qml/home"
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int step
    readonly property Item current: pageStack.currentPage
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property var icons: [Qt.resolvedUrl("../../qml/icons/more.svg"), Qt.resolvedUrl("../../qml/icons/list-remove.svg")]
    readonly property var steps: [
        function() {
            for (var i = 0; i < files.count; ++i) {
                if (files.itemAt(i).document.status !== "ready")
                    return false
            }
            for (i = 0; i < files.count; ++i)
                files.itemAt(i).document.remember(0, 0, 0)
            return true
        },
        function() {
            if (Recent.count !== 3 + files.count || grid().count !== Recent.count - 1)
                return false
            slides.document = files.itemAt(0).document
            Find.same(edges(), "0 " + current.width, "edges of a row of three")
            scrollTo(9)
            return true
        },
        function() {
            Find.same(shows(9), true, "row on top after scrolling")
            var tall = slides.itemAt(0, slides.contentY + slides.headerItem.height + 1).height
            Find.same(slideAt(tall, 0.7, 0.2), 0, "slide when only that one is in sight")
            Find.same(slideAt(tall, 0.7, 0.5), 0, "slide when less of the next is in sight")
            Find.same(slideAt(tall, 0.7, 0.9), 1, "slide when more of the next is in sight")
            Find.same(slideAt(tall, 0.3, 1.5), 0, "slide when most of it is in sight")
            current.allowedOrientations = Orientation.Landscape
            return true
        },
        function() {
            if (current.orientation !== Orientation.Landscape || grid().width > current.width || !shows(9))
                return false
            var word = Find.named(current, "section")
            Find.same(Math.round(word.mapToItem(current, word.width, 0).x), Math.round(current.width - Theme.horizontalPageMargin), "end of the heading over the right half")
            Find.same(edges().split(" ")[1], String(current.width), "right edge of the right half")
            scrollTo(6)
            current.allowedOrientations = Orientation.Portrait
            return true
        },
        function() {
            if (current.orientation !== Orientation.Portrait || grid().width < current.width || !shows(6))
                return false
            var drag = Find.named(current, "drag")
            grid().positionViewAtIndex(3, GridView.Beginning)
            grid().currentIndex = 3
            drag.begin(grid().currentItem, 4, 5, 5)
            drag.move(grid().currentItem, 5, 6 + 2 * Theme.startDragDistance)
            drag.letGo(grid().currentItem)
            Recent.unselect()
            Find.same(grid().row, 3, "row on top after dragging")
            picture.source = icons[0]
            return true
        },
        function() {
            if (!picture.shown)
                return false
            picture.source = icons[1]
            Find.same(picture.shown + " " + picture.loaded, "true " + icons[0], "picture while the next one loads")
            return true
        },
        function() {
            if (picture.loaded !== icons[1].toString())
                return false
            Find.same(picture.shown, true, "next picture once it is loaded")
            picture.source = ""
            Find.same(picture.shown, false, "picture without a source")
            reachedEnd = true
            return true
        }
    ]

    function grid() {
        return Find.named(current, "recent")
    }

    function shows(row) {
        return grid().indexAt(grid().cellWidth / 2, grid().contentY + grid().cellHeight / 2) === row
    }

    function scrollTo(row) {
        grid().positionViewAtIndex(row, GridView.Beginning)
        grid().movementEnded()
    }

    function slideAt(tall, above, height) {
        slides.height = tall * height
        slides.contentY = slides.originY + slides.headerItem.height + tall * above
        return slides.position().page
    }

    function edges() {
        grid().currentIndex = 0
        var first = Find.named(grid().currentItem, "picture").mapToItem(current, 0, 0).x
        grid().currentIndex = 2
        var last = Find.named(grid().currentItem, "picture")
        return first + " " + last.mapToItem(current, last.width, 0).x
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/HomePage.qml")

    FilePicture {
        id: picture

        width: 40
        height: 40
    }
    SlidesBody {
        id: slides

        width: 400
        height: 400
    }
    Repeater {
        id: files

        model: 15

        Item {
            property alias document: talk

            Document {
                id: talk

                path: window.folder + new Array(index + 1).join("./") + "talk.pptx"
                layoutWidth: 400
            }
        }
    }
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
