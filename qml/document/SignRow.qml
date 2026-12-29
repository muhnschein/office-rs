// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: row

    property alias sign: picture.source
    property alias text: word.text
    property alias value: chosen.text
    property string swatch

    height: Theme.itemSizeSmall
    Accessible.role: Accessible.Button
    Accessible.name: value.length > 0 ? text + ", " + value : text

    Sign {
        id: picture

        x: Theme.horizontalPageMargin
        anchors.verticalCenter: parent.verticalCenter
        highlighted: row.highlighted
    }
    Label {
        id: word

        anchors {
            left: picture.right
            leftMargin: Theme.paddingLarge
            verticalCenter: parent.verticalCenter
        }
        color: row.highlighted ? Theme.highlightColor : Theme.primaryColor
    }
    Label {
        id: chosen

        objectName: "value"
        anchors {
            left: word.right
            leftMargin: Theme.paddingLarge
            right: parent.right
            rightMargin: Theme.horizontalPageMargin
            verticalCenter: parent.verticalCenter
        }
        truncationMode: TruncationMode.Fade
        color: Theme.highlightColor
    }
    Rectangle {
        objectName: "swatch"
        anchors {
            left: word.right
            leftMargin: Theme.paddingLarge
            verticalCenter: parent.verticalCenter
        }
        visible: row.swatch.length > 0
        width: Theme.iconSizeSmall
        height: width
        color: row.swatch.length > 0 ? row.swatch : "transparent"
        border {
            width: Math.max(1, Theme.paddingSmall / 6)
            color: Theme.highlightColor
        }
    }
}
