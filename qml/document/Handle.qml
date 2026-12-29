// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

MouseArea {
    id: handle

    property Item space
    property bool above

    signal grabbed()
    signal movedTo(real px, real py)

    width: Theme.itemSizeSmall
    height: Theme.itemSizeSmall
    preventStealing: true
    onPressed: grabbed()
    onPositionChanged: {
        var point = mapToItem(space, mouse.x, mouse.y)
        movedTo(point.x, point.y + height * (above ? 0.7 : -0.7))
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
