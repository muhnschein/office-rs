// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

MouseArea {
    id: handle

    property Item space
    property Item motion
    property var area
    property real zoom
    property bool above
    property real inset
    property real grabX
    property real grabY
    property bool held
    property point finger
    property real startX
    property real startY
    property bool dragged
    property bool ringed
    readonly property color ink: Theme.colorScheme === Theme.DarkOnLight ? Theme.highlightColor : Theme.highlightDimmerColor

    signal taken(real px, real py)
    signal movedTo(real px, real py)
    signal tapped()
    signal missed(real px, real py)

    function line(x, y) {
        var point = mapToItem(space, x, y)
        return Qt.point(point.x - grabX, point.y - grabY + (above ? Theme.paddingMedium : -Theme.paddingMedium))
    }
    function isKnob(x, y) {
        var fromLine = above ? height - y : y
        return Math.abs(x - width / 2) <= Theme.paddingLarge + Theme.paddingSmall
                && fromLine <= Theme.paddingLarge + 2 * Theme.paddingMedium
    }
    function take(x, y) {
        grabX = x - width / 2 + (above ? -inset : inset)
        grabY = above ? y - height : y
        startX = x
        startY = y
        dragged = false
    }
    function move(x, y) {
        if (!dragged && Math.max(Math.abs(x - startX), Math.abs(y - startY)) < Theme.startDragDistance)
            return
        if (!dragged) {
            var from = line(startX, startY)
            dragged = true
            taken(from.x, from.y)
            held = true
        }
        var at = line(x, y)
        finger = mapToItem(space, x, y)
        movedTo(at.x, at.y)
    }
    function click(x, y) {
        if (dragged)
            return
        var point = mapToItem(space, x, y)
        if (isKnob(x, y))
            tapped()
        else
            missed(point.x, point.y)
    }

    x: area ? area.x * zoom - width / 2 : 0
    y: area ? motion.toView(area.y * zoom) + (above ? -height : area.height * zoom) : 0
    width: Theme.itemSizeSmall
    height: Theme.itemSizeSmall
    preventStealing: true
    onPressed: take(mouse.x, mouse.y)
    onPositionChanged: move(mouse.x, mouse.y)
    onPressedChanged: {
        if (!pressed)
            held = false
    }
    onClicked: click(mouse.x, mouse.y)

    Rectangle {
        y: handle.above ? handle.height - height : 0
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.max(2, Theme.paddingSmall / 4)
        height: Theme.paddingMedium
        color: handle.ink
    }
    Rectangle {
        y: handle.above ? handle.height - Theme.paddingMedium - height : Theme.paddingMedium
        anchors.horizontalCenter: parent.horizontalCenter
        width: Theme.paddingLarge
        height: width
        radius: width / 2
        color: handle.ink
        border {
            width: handle.ringed ? Math.max(2, Theme.paddingSmall / 4) : 0
            color: Theme.highlightBackgroundColor
        }
        scale: handle.held ? 1.5 : 1
    }
}
