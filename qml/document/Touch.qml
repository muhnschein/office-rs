// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

MouseArea {
    property real pressX
    property real pressY
    property bool swiped

    signal tapped(real px, real py)
    signal held(real px, real py)

    function press(px, py) {
        pressX = px
        pressY = py
        swiped = false
    }
    function move(px, py) {
        if (Math.max(Math.abs(px - pressX), Math.abs(py - pressY)) >= Theme.startDragDistance)
            swiped = true
    }
    function release(px, py) {
        move(px, py)
        if (!swiped)
            tapped(px, py)
    }
    function hold(px, py) {
        move(px, py)
        if (!swiped)
            held(px, py)
    }

    onPressed: press(mouse.x, mouse.y)
    onPositionChanged: move(mouse.x, mouse.y)
    onClicked: release(mouse.x, mouse.y)
    onPressAndHold: hold(mouse.x, mouse.y)
}
