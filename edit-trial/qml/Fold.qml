// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: fold

    default property alias tools: holder.data
    property real toolsHeight
    readonly property real paperAbove: Theme.itemSizeExtraSmall * 0.6
    readonly property real paperBelow: Theme.paddingSmall
    readonly property real fullHeight: paperAbove + toolsHeight + paperBelow

    clip: true

    Rectangle {
        width: parent.width
        height: fold.fullHeight
        color: "white"
    }
    MouseArea {
        width: parent.width
        height: fold.fullHeight
    }
    Item {
        id: holder

        y: fold.paperAbove
        width: parent.width
        height: fold.toolsHeight

        Rectangle {
            anchors.fill: parent
            color: Theme.overlayBackgroundColor
        }
        Rectangle {
            anchors.fill: parent
            color: Theme.rgba(Theme.highlightBackgroundColor, 0.3)
        }
    }
    Repeater {
        model: 2

        Rectangle {
            y: fold.paperAbove + index * fold.toolsHeight - height / 2
            width: fold.width
            height: Math.max(2, Theme.paddingSmall / 6)
            color: Theme.highlightColor
        }
    }
}
