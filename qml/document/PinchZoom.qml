// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

Item {
    id: zoomer

    property Item flick
    property real zoom
    property real least
    property real most
    property bool floats
    property var toPaper
    property var toContent
    property bool active
    property bool stepping
    property real startZoom
    property var held
    property var beside
    property real seenAt

    signal stretched(real to)
    signal finished()

    function within(place, room) {
        return Math.max(floats ? Math.min(0, room) : 0, Math.min(place, Math.max(0, room)))
    }

    function hold(px, py) {
        held = toPaper(flick.contentX + px, flick.contentY + py)
        var place = toContent(held)
        beside = { x: flick.contentX + px - place.x, y: flick.contentY + py - place.y }
        seenAt = place.y - flick.contentY
    }

    function keepUnder(px, py) {
        var place = toContent(held)
        flick.contentX = within(place.x + beside.x - px, flick.contentWidth - flick.width)
        flick.contentY = Math.max(0, Math.min(place.y + beside.y - py, flick.contentHeight - flick.height))
        seenAt = place.y - flick.contentY
    }

    Fingers {
        objectName: "fingers"
        anchors.fill: parent
        slack: Theme.startDragDistance
        onLed: if (zoomer.flick.steer) zoomer.flick.steer(dx, dy)
        onBegan: {
            zoomer.active = true
            zoomer.flick.cancelFlick()
            zoomer.startZoom = zoomer.zoom
            var at = mapToItem(zoomer.flick, px, py)
            zoomer.hold(at.x, at.y)
        }
        onMoved: {
            zoomer.stepping = true
            zoomer.stretched(Math.max(zoomer.least, Math.min(zoomer.most, zoomer.startZoom * by)))
            var at = mapToItem(zoomer.flick, px, py)
            zoomer.keepUnder(at.x, at.y)
            zoomer.stepping = false
        }
        onEnded: {
            zoomer.flick.contentX = Math.round(zoomer.flick.contentX)
            zoomer.flick.contentY = Math.round(zoomer.flick.contentY)
            zoomer.active = false
            zoomer.finished()
        }
    }
}
