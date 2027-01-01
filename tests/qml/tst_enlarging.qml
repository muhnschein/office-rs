// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/document"
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int done
    readonly property real lineHeight: 40
    readonly property var steps: [
        { until: atRest, check: takeInTheMiddle },
        { until: atRest, check: aboveTheFinger },
        { until: atRest, check: takeAtTheTop },
        { until: atRest, check: belowTheEdge },
        { until: atRest, check: takeAgain },
        { until: atRest, check: pullDown },
        { until: shrinking, check: takeAtOnce },
        { until: atRest, check: letGo },
        { until: atRest, check: takeForTheWayDown },
        { until: atRest, check: wayDownBeforeTheEdge },
        { until: atRest, check: takeForTheWayDown },
        { until: atRest, check: lineThatStaysBehind },
        { until: atRest, check: takeNearTheEdge },
        { until: atRest, check: trembleNearTheEdge },
        { until: atRest, check: takeAtPicture },
        { until: atRest, check: closeToTheFinger },
        { until: atRest, check: pageGone }
    ]

    function atRest() {
        return lens().animationRunning === false
    }

    function lens() {
        return window._contentScale
    }

    function take(y) {
        marker.area = Qt.rect(200, y, 0, lineHeight)
        marker.take(marker.width / 2, marker.middle)
    }

    function touch(x, y) {
        var at = marker.mapFromItem(window._rotatingItem, x, y)
        marker.move(at.x, at.y)
    }

    function line() {
        return marker.mapToItem(window._rotatingItem, marker.width / 2, marker.edge - marker.length)
    }

    function takeInTheMiddle() {
        Find.same(lens().xScale, 1, "size of the page before")
        take(400)
        Find.same(marker.held + " " + lens().animationRunning, "true true", "page grows once a marker is held")
        var heard = moves
        touch(230, 440)
        Find.same(moves, heard, "moves while the page grows")
    }

    function aboveTheFinger() {
        Find.same(lens().xScale + " " + lens().yScale, "2 2", "size of the page while a marker is held")
        var bottom = line().y + 2 * lineHeight
        Find.same(Math.abs(bottom - (400 + lineHeight - Theme.itemSizeSmall / 2)) < 1, true, "held line above its old place (" + bottom + ")")
        touch(300, 420)
        var place = marker.mapToItem(window._rotatingItem, 0, 0)
        var shown = space.mapToItem(window._rotatingItem, movedTo.x, movedTo.y)
        Find.same(Math.abs(shown.x - 300) < 1, true, "place for the line right above the finger (" + shown.x + ")")
        Find.same(shown.y < 420 - Theme.itemSizeSmall / 2, true, "place for the line clear of the finger (" + shown.y + ")")
        marker.held = false
    }

    function takeAtTheTop() {
        Find.same(lens().xScale, 1, "size of the page after")
        take(5)
    }

    function belowTheEdge() {
        Find.same(line().y >= Theme.paddingLarge - 1, true, "line at the top of the page in sight (" + line().y + ")")
        marker.held = false
    }

    function takeAgain() {
        take(100)
    }

    function shrinking() {
        return lens().animationRunning && lens().xScale < 1.9
    }

    function takeAtOnce() {
        take(400)
    }

    function letGo() {
        Find.same(lens().xScale, 2, "size of the page after a quick second touch")
        marker.held = false
    }

    function pullDown() {
        var height = window._rotatingItem.height
        for (var i = 0; i < 30; ++i) {
            touch(200, height - 5)
            marker.area = Qt.rect(200, Math.min(height - lineHeight, movedTo.y - lineHeight / 2), 0, lineHeight)
        }
        Find.same(movedTo.y > height - Theme.itemSizeLarge, true, "way to the lower end of the page (" + movedTo.y + " of " + height + ")")
        Find.same(line().y + 2 * lineHeight <= height + 1, true, "line in sight at the lower end")
        marker.held = false
    }

    function takeForTheWayDown() {
        take(60)
    }

    function drag(y) {
        touch(200, y)
        marker.area = Qt.rect(200, movedTo.y - lineHeight / 2, 0, lineHeight)
        return Math.round(lens().origin.y)
    }

    function wayDownBeforeTheEdge() {
        var height = window._rotatingItem.height
        var before = drag(height - Theme.itemSizeLarge)
        var halfway = drag(height - Theme.itemSizeLarge / 2)
        Find.same(halfway > before && halfway < height, true, "page follows before the finger is at the edge (" + [before, halfway, height] + ")")
        Find.same(drag(height - Theme.itemSizeLarge / 2 - 5), halfway, "page while the finger goes back")
        for (var i = 1; i < 4; ++i)
            drag(height - 2 * Theme.paddingLarge + i)
        Find.same(drag(height - 2 * Theme.paddingLarge + i), height, "end of the page in sight before the finger is at the edge")
        marker.held = false
    }

    function lineThatStaysBehind() {
        var height = window._rotatingItem.height
        var places = []
        for (var i = 0; i < 8; ++i) {
            touch(200, height - Theme.itemSizeLarge + 15 * i)
            places.push(Math.round(lens().origin.y))
        }
        Find.same(places.join(), places.slice().sort(function(one, other) { return one - other }).join(), "page goes down without jumping back")
        Find.same(line().y >= Theme.paddingLarge, true, "line that can't follow stays in sight (" + line().y + ")")
        marker.held = false
    }

    function takeNearTheEdge() {
        take(window._rotatingItem.height - 110)
    }

    function trembleNearTheEdge() {
        var height = window._rotatingItem.height
        var before = Math.round(lens().origin.y)
        touch(200, height - 90)
        touch(200, height - 88)
        Find.same(Math.round(lens().origin.y) + " " + marker.brink, before + " 0", "page after a tremble near the edge")
        touch(200, height - 70)
        Find.same(marker.brink, 1, "finger near the lower edge")
        touch(200, height - Theme.itemSizeLarge - 5)
        Find.same(marker.brink, 0, "finger away from the edges")
        touch(200, Theme.itemSizeLarge - 5)
        Find.same(marker.brink, -1, "finger near the upper edge")
        marker.held = false
    }

    function takeAtPicture() {
        marker.area = Qt.rect(200, 100, 0, 110)
        marker.take(marker.width / 2, marker.middle)
    }

    function closeToTheFinger() {
        var y = window._rotatingItem.height - 10
        touch(230, y)
        var way = y - space.mapToItem(window._rotatingItem, movedTo.x, movedTo.y).y
        Find.same(way <= 1.5 * Theme.itemSizeSmall + 1, true, "place close to the finger beside a picture (" + way + ")")
        marker.held = false
    }

    function pageGone() {
        Find.same(lens().xScale, 1, "size of the page at the end")
        marker.window = ({})
        take(400)
        marker.move(marker.width / 2 + 50, marker.middle + 50)
        Find.same(marker.held + " " + Math.round(movedTo.x), "true 250", "marker dragged in a window that can't grow")
        marker.held = false
        reachedEnd = true
    }

    property point movedTo
    property int moves

    initialPage: Page {
        Item {
            id: space

            anchors.fill: parent

            Item {
                id: motion

                function toView(y) { return y }
            }
            Handle {
                id: marker

                eager: true
                window: __silica_applicationwindow_instance
                space: space
                motion: motion
                zoom: 1
                onMovedTo: {
                    window.movedTo = Qt.point(px, py)
                    window.moves += 1
                }
            }
        }
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (!window.steps[window.done].until())
                return
            window.steps[window.done].check()
            window.done += 1
        }
    }
}
