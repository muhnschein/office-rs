// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: gap

    property string place
    property string content
    property bool cutsPaper: true
    property bool covers
    default property alias tools: tools.data
    readonly property real paperAbove: cutsPaper ? Theme.itemSizeExtraSmall * 0.6 : 0
    readonly property real toolsHeight: tools.childrenRect.height
    readonly property real fullHeight: paperAbove + toolsHeight

    clip: true

    Rectangle {
        width: parent.width
        height: gap.paperAbove
    }
    Item {
        y: gap.paperAbove
        width: parent.width
        height: gap.toolsHeight

        Rectangle {
            anchors.fill: parent
            visible: gap.covers
            color: Theme.overlayBackgroundColor
        }
        Rectangle {
            objectName: "gapGround"
            anchors.fill: parent
            color: Theme.rgba(Theme.highlightBackgroundColor, Theme.highlightBackgroundOpacity)
        }
        Row {
            id: title

            x: Theme.horizontalPageMargin
            height: gap.place.length > 0 ? Theme.itemSizeSmall : 0
            visible: height > 0
            spacing: Theme.paddingMedium

            Label {
                id: name

                objectName: "gapPlace"
                height: parent.height
                verticalAlignment: Text.AlignVCenter
                color: Theme.highlightColor
                text: gap.place
            }
            Label {
                objectName: "gapContent"
                width: gap.width - 2 * title.x - 2 * title.spacing - name.width - Theme.itemSizeMedium
                height: parent.height
                verticalAlignment: Text.AlignVCenter
                truncationMode: TruncationMode.Fade
                textFormat: Text.PlainText
                text: gap.content
            }
        }
        Item {
            id: tools

            width: parent.width
        }
    }
}
