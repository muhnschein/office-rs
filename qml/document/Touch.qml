// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

MouseArea {
    property real pressX
    property real pressY
    property bool swiped
    property bool holding
    property bool dragging
    property var heldAt

    signal tapped(real px, real py)
    signal held(real px, real py)
    signal dragged(real px, real py)

    function isFar(one, other) {
        return Math.max(Math.abs(one.x - other.x), Math.abs(one.y - other.y)) >= Theme.startDragDistance
    }
    function press(px, py) {
        pressX = px
        pressY = py
        swiped = false
    }
    function move(px, py) {
        if (isFar(Qt.point(px, py), Qt.point(pressX, pressY)))
            swiped = true
        if (!holding)
            return
        dragging = dragging || isFar(mapToItem(null, px, py), heldAt)
        if (dragging)
            dragged(px, py)
    }
    function release(px, py) {
        move(px, py)
        if (!swiped)
            tapped(px, py)
    }
    function hold(px, py) {
        move(px, py)
        if (swiped)
            return
        heldAt = mapToItem(null, px, py)
        held(px, py)
    }
    function leave() {
        holding = false
        dragging = false
    }

    preventStealing: holding
    onPressed: press(mouse.x, mouse.y)
    onPositionChanged: move(mouse.x, mouse.y)
    onClicked: release(mouse.x, mouse.y)
    onPressAndHold: hold(mouse.x, mouse.y)
    onPressedChanged: {
        if (!pressed)
            leave()
    }
}
