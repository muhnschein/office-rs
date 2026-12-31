// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

MouseArea {
    id: handle

    property Item space
    property Item motion
    property var area
    property var other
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
    property real room: Theme.itemSizeSmall
    property bool centred: true
    readonly property real size: Math.round(Theme.iconSizeSmall / 4) * 2
    readonly property real overlap: centred ? Math.max(Theme.paddingMedium, (length + size) / 2) : 0
    readonly property real edge: above ? height - overlap : overlap
    readonly property real middle: !centred ? edge + size / 2 : above ? edge + length / 2 : edge - length / 2
    readonly property real length: area ? area.height * zoom : 0
    readonly property color ink: Theme.colorScheme === Theme.DarkOnLight ? Theme.highlightColor : Theme.highlightDimmerColor

    signal taken(real px, real py)
    signal movedTo(real px, real py)
    signal tapped()
    signal missed(real px, real py)

    function line(x, y) {
        var point = mapToItem(space, x, y)
        return Qt.point(point.x - grabX, point.y - grabY + (above ? Theme.paddingMedium : -Theme.paddingMedium))
    }
    function reaches(x, y) {
        var beside = other && Math.abs(other.y - area.y) < Math.max(area.height, other.height) / 2
        var inwards = (x - width / 2) * (beside ? other.x < area.x ? -1 : 1 : above ? 1 : -1)
        var reach = beside ? Math.min(Theme.paddingLarge, Math.abs(other.x - area.x) * zoom / 2) : Theme.paddingLarge
        return !centred || (above ? y < edge : y > edge) || inwards <= reach
    }
    function isKnob(x, y) {
        return Math.abs(x - width / 2) <= Theme.paddingLarge + Theme.paddingSmall
                && Math.abs(y - middle) <= Theme.paddingLarge + 2 * Theme.paddingMedium
    }
    function take(x, y) {
        grabX = x - width / 2 + (above ? -inset : inset)
        grabY = y - edge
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
        if (!centred && isKnob(x, y))
            tapped()
        else
            missed(point.x, point.y)
    }

    x: area ? area.x * zoom - width / 2 : 0
    y: area ? motion.toView(area.y * zoom) + (above ? 0 : length) - edge : 0
    width: Theme.itemSizeSmall
    height: room + overlap
    preventStealing: true
    onPressed: {
        mouse.accepted = reaches(mouse.x, mouse.y)
        if (mouse.accepted)
            take(mouse.x, mouse.y)
    }
    onPositionChanged: move(mouse.x, mouse.y)
    onPressedChanged: {
        if (!pressed)
            held = false
    }
    onClicked: click(mouse.x, mouse.y)

    Rectangle {
        objectName: "dot"
        x: Math.round((handle.width - width) / 2)
        y: Math.round(handle.held ? handle.edge - (handle.above ? 0 : handle.length) : handle.middle - handle.size / 2)
        width: handle.held ? 2 : handle.size
        height: handle.held ? handle.length : width
        radius: handle.held ? 0 : width / 2
        color: handle.held && handle.ringed ? Theme.highlightBackgroundColor : handle.ink
        border {
            width: handle.ringed && !handle.held ? Math.max(2, Theme.paddingSmall / 4) : 0
            color: Theme.highlightBackgroundColor
        }
    }
}
