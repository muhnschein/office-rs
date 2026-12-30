// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

MouseArea {
    id: handle

    property Item space
    property bool above
    property bool dragged
    property real startX
    property real startY

    signal grabbed()
    signal movedTo(real px, real py)

    function press(px, py) {
        startX = px
        startY = py
        dragged = false
        grabbed()
    }

    function move(px, py) {
        if (Math.max(Math.abs(px - startX), Math.abs(py - startY)) >= Theme.startDragDistance)
            dragged = true
        if (dragged)
            movedTo(px, py + height * (above ? 0.7 : -0.7))
    }

    width: Theme.itemSizeSmall
    height: Theme.itemSizeSmall
    preventStealing: true
    onPressed: {
        var point = mapToItem(space, mouse.x, mouse.y)
        press(point.x, point.y)
    }
    onPositionChanged: {
        var point = mapToItem(space, mouse.x, mouse.y)
        move(point.x, point.y)
    }
    onPressedChanged: if (!pressed) dragged = false

    Rectangle {
        y: handle.above ? handle.height - height : 0
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.max(2, Theme.paddingSmall / 4)
        height: Theme.paddingMedium
        color: Theme.highlightDimmerColor
    }
    Rectangle {
        y: handle.above ? handle.height - Theme.paddingMedium - height : Theme.paddingMedium
        anchors.horizontalCenter: parent.horizontalCenter
        width: Theme.paddingLarge
        height: width
        radius: width / 2
        color: Theme.highlightDimmerColor
        scale: handle.pressed ? 1.5 : 1
    }
}
