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
    property real grabX
    property real grabY
    property bool held
    property bool ringed
    readonly property color ink: Theme.colorScheme === Theme.DarkOnLight ? Theme.highlightColor : Theme.highlightDimmerColor

    signal taken(real px, real py)
    signal movedTo(real px, real py)

    function line(x, y) {
        var point = mapToItem(space, x, y)
        return Qt.point(point.x - grabX, point.y - grabY + (above ? Theme.paddingMedium : -Theme.paddingMedium))
    }
    function take(x, y) {
        grabX = x - width / 2
        grabY = above ? y - height : y
        var at = line(x, y)
        taken(at.x, at.y)
        held = true
    }
    function move(x, y) {
        var at = line(x, y)
        movedTo(at.x, at.y)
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
