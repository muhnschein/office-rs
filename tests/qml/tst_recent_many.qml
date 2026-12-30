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
    property bool turning
    property int kept
    property string sides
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
            current._verticalDimensionLandscapeRestricted = current._verticalDimension - 10
            current.allowedOrientations = Orientation.Landscape
            return true
        },
        function() {
            if (current.orientation !== Orientation.Landscape || grid().width > current.width || !shows(9))
                return false
            Find.same(grid().contentY, 3 * grid().cellHeight, "place of the fourth row after turning")
            Find.same(current.width, current._verticalDimension - 10, "width beside a camera cutout")
            var word = Find.named(current, "section")
            Find.same(Math.round(word.mapToItem(current, word.width, 0).x), Math.round(current.width - Theme.horizontalPageMargin), "end of the heading over the right half")
            Find.same(edges().split(" ")[1], String(current.width), "right edge of the right half")
            scrollTo(6)
            turning = true
            current.allowedOrientations = Orientation.Portrait
            return true
        },
        function() {
            return current.orientation === Orientation.Portrait && grid().width > current.width && !!grid().pullDownMenu
        },
        function() {
            Find.same(current.orientationTransitionRunning + " " + shows(6), "true true", "row on top while the page still turns")
            Find.same(grid().contentY, 2 * grid().cellHeight, "place of the third row after turning back")
            turning = false
            current.orientationTransitionRunning = false
            return true
        },
        function() {
            var drag = Find.named(current, "drag")
            var touch = Find.named(current, "touch")
            grid().positionViewAtBeginning()
            drag.begin(touch, 1, 5, 5)
            grid().positionViewAtIndex(6, GridView.Beginning)
            Find.same(drag.holder === touch, true, "still held after scrolling")
            var edge = touch.mapFromItem(grid(), grid().width - 1, grid().height - 1)
            Find.same(touch.contains(edge) && touch.contains(touch.mapFromItem(grid(), 1, 1)), true, "whole grid takes touches after scrolling")
            grid().currentIndex = 7
            var under = grid().currentItem.mapToItem(touch, 5, 5)
            touch.press(under.x, under.y)
            Find.same(touch.row, 7, "file pressed after scrolling")
            grid().positionViewAtBeginning()
            grid().movementEnded()
            drag.move(touch, 5, touch.height - drag.bottomInset - 1)
            return true
        },
        function() {
            var drag = Find.named(current, "drag")
            if (grid().row < 3)
                return false
            drag.move(Find.named(current, "touch"), -9, grid().height / 2)
            Find.same(drag.speed + " " + shows(grid().row), "0 true", "row on top after a drag that scrolled")
            kept = grid().row
            current._verticalDimensionLandscapeRestricted = current._verticalDimension
            current.allowedOrientations = Orientation.Landscape
            return true
        },
        function() {
            if (current.orientation !== Orientation.Landscape || grid().width > current.width)
                return false
            Find.same(Find.named(current, "drag").holder, null, "drag after turning under the finger")
            Find.same(grid().row + " " + shows(kept), kept + " true", "row on top after turning under the finger")
            Find.same(Recent.selectedCount > 0, true, "files still selected after turning under the finger")
            Find.same(sides, "half whole half", "large file each time the page took its new size")
            Recent.unselect()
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

    Connections {
        target: window.current
        onOrientationTransitionRunningChanged: {
            if (window.turning && !target.orientationTransitionRunning)
                target.orientationTransitionRunning = true
        }
        onSettledChanged: {
            if (target.settled)
                window.sides = (window.sides + (Find.named(target, "latest").width < target.width ? " half" : " whole")).trim()
        }
    }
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
