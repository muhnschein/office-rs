// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: gap

    property bool lateTools
    property bool wanted
    property string place
    property alias toolsReady: loader.active
    readonly property real paperAbove: Theme.itemSizeExtraSmall * 0.6
    readonly property real paperBelow: Theme.paddingSmall
    readonly property real toolsHeight: loader.item ? loader.item.height : 0
    readonly property real fullHeight: paperAbove + toolsHeight + paperBelow

    clip: true

    Rectangle {
        width: parent.width
        height: gap.paperAbove
        color: "#fcfdfb"
    }
    Rectangle {
        y: gap.paperAbove
        width: parent.width
        height: gap.toolsHeight
        color: Theme.overlayBackgroundColor
    }
    Rectangle {
        y: gap.paperAbove
        width: parent.width
        height: gap.toolsHeight
        gradient: Gradient {
            GradientStop { position: 0; color: Theme.rgba(Theme.highlightBackgroundColor, 0.45) }
            GradientStop { position: 0.6; color: Theme.rgba(Theme.highlightBackgroundColor, 0.2) }
            GradientStop { position: 1; color: Theme.rgba(Theme.highlightBackgroundColor, 0.45) }
        }
    }
    Loader {
        id: loader

        y: gap.paperAbove
        active: gap.wanted || !gap.lateTools
        sourceComponent: Component {
            Item {
                width: gap.width
                height: tools.y + tools.height

                Label {
                    id: name

                    visible: gap.place.length > 0
                    x: Theme.horizontalPageMargin
                    height: gap.place.length > 0 ? Theme.itemSizeExtraSmall : 0
                    verticalAlignment: Text.AlignVCenter
                    color: Theme.highlightColor
                    text: gap.place
                }
                Tools {
                    id: tools

                    y: name.height
                    width: gap.width
                }
            }
        }
    }
    Rectangle {
        y: gap.paperAbove + gap.toolsHeight
        width: parent.width
        height: gap.paperBelow
        color: "#fcfdfb"
    }
    Repeater {
        model: 2

        Rectangle {
            y: gap.paperAbove + index * gap.toolsHeight - height / 2
            width: gap.width
            height: Math.max(2, Theme.paddingSmall / 6)
            color: Theme.highlightColor
        }
    }
}
