// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: gap

    property string place
    property string content
    property string copied
    readonly property real paperAbove: Theme.itemSizeExtraSmall * 0.6
    readonly property real paperBelow: Theme.paddingSmall
    readonly property real toolsHeight: tools.y + tools.height
    readonly property real fullHeight: paperAbove + toolsHeight + paperBelow

    clip: true

    MouseArea {
        objectName: "gapTouch"
        anchors.fill: parent
    }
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
            color: Theme.overlayBackgroundColor
        }
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0; color: Theme.rgba(Theme.highlightBackgroundColor, 0.45) }
                GradientStop { position: 0.6; color: Theme.rgba(Theme.highlightBackgroundColor, 0.2) }
                GradientStop { position: 1; color: Theme.rgba(Theme.highlightBackgroundColor, 0.45) }
            }
        }
        Row {
            id: title

            x: Theme.horizontalPageMargin
            height: gap.place.length > 0 ? Theme.itemSizeExtraSmall : 0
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
                width: gap.width - 2 * title.x - title.spacing - name.width
                height: parent.height
                verticalAlignment: Text.AlignVCenter
                truncationMode: TruncationMode.Fade
                textFormat: Text.PlainText
                text: gap.content
            }
        }
        Row {
            id: tools

            y: title.height
            height: Theme.itemSizeMedium

            ToolButton {
                objectName: "copy"
                width: gap.width / 4
                icon: "image://theme/icon-m-clipboard"
                //% "Copy"
                text: qsTrId("office-document-copy")
                onClicked: Clipboard.text = gap.copied
            }
        }
        Repeater {
            model: [0, parent.height]

            Rectangle {
                y: modelData - height / 2
                width: gap.width
                height: Math.max(2, Theme.paddingSmall / 6)
                color: Theme.highlightColor
            }
        }
    }
    Rectangle {
        y: gap.paperAbove + gap.toolsHeight
        width: parent.width
        height: gap.paperBelow
    }
}
