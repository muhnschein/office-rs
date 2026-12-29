// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

MouseArea {
    id: handle

    property Item space
    property GapMotion motion
    property var area
    property real zoom
    property bool above
    property real grabX
    property real grabY

    signal movedTo(real px, real py)

    x: area ? area.x * zoom - width / 2 : 0
    y: area ? motion.toView(area.y * zoom) + (above ? -height : area.height * zoom) : 0
    width: Theme.itemSizeSmall
    height: Theme.itemSizeSmall
    preventStealing: true
    onPressed: {
        grabX = mouse.x - width / 2
        grabY = above ? mouse.y - height : mouse.y
    }
    onPositionChanged: {
        var point = mapToItem(space, mouse.x, mouse.y)
        movedTo(point.x - grabX, point.y - grabY + (above ? Theme.paddingMedium : -Theme.paddingMedium))
    }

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
