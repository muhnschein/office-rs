// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: frame

    property rect hole
    readonly property color color: Theme.rgba(Theme.highlightDimmerColor, 1 - Theme.opacityLow)
    readonly property real startX: Math.max(0, Math.min(width, hole.x - x))
    readonly property real endX: Math.max(startX, Math.min(width, hole.x + hole.width - x))
    readonly property real startY: Math.max(0, Math.min(height, hole.y - y))
    readonly property real endY: Math.max(startY, Math.min(height, hole.y + hole.height - y))

    Rectangle {
        width: parent.width
        height: frame.startY
        color: frame.color
    }
    Rectangle {
        y: frame.startY
        width: frame.startX
        height: frame.endY - frame.startY
        color: frame.color
    }
    Rectangle {
        x: frame.endX
        y: frame.startY
        width: parent.width - x
        height: frame.endY - frame.startY
        color: frame.color
    }
    Rectangle {
        y: frame.endY
        width: parent.width
        height: parent.height - y
        color: frame.color
    }
}
