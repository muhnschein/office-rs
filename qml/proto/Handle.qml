// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

MouseArea {
    id: handle

    property Item space
    readonly property bool held: pressed
    signal movedTo(real px, real py)

    width: Theme.itemSizeSmall
    height: Theme.itemSizeSmall
    preventStealing: true
    onPositionChanged: {
        var point = mapToItem(space, mouse.x, mouse.y)
        movedTo(point.x, point.y - height * 0.7)
    }

    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.max(2, Theme.paddingSmall / 4)
        height: Theme.paddingMedium
        color: Theme.highlightDimmerColor
    }
    Rectangle {
        y: Theme.paddingMedium
        anchors.horizontalCenter: parent.horizontalCenter
        width: Theme.paddingLarge
        height: width
        radius: width / 2
        color: Theme.highlightDimmerColor
        scale: handle.pressed ? 1.5 : 1
    }
}
