// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

SilicaItem {
    id: bar

    property bool open
    property alias text: position.text

    signal closed()

    height: Theme.itemSizeLarge
    enabled: open
    opacity: open ? 1 : 0
    visible: opacity > 0

    Behavior on opacity { FadeAnimation { } }

    MouseArea {
        anchors.fill: parent
    }
    Rectangle {
        anchors.fill: parent
        color: "black"
    }
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: Theme.rgba(bar.palette.highlightBackgroundColor, 0.45) }
            GradientStop { position: 1; color: Theme.rgba(bar.palette.highlightBackgroundColor, 0.2) }
        }
    }
    Rectangle {
        width: parent.width
        height: Math.max(2, Theme.paddingSmall / 6)
        color: bar.palette.highlightColor
    }
    IconButton {
        objectName: "close"
        x: Theme.horizontalPageMargin - Theme.paddingMedium
        anchors.verticalCenter: parent.verticalCenter
        icon.source: "image://theme/icon-m-cancel"
        onClicked: bar.closed()
    }
    Label {
        id: position

        objectName: "position"
        anchors {
            right: parent.right
            rightMargin: Theme.horizontalPageMargin
            verticalCenter: parent.verticalCenter
        }
        font.pixelSize: Theme.fontSizeLarge
        font.family: Theme.fontFamilyHeading
        color: bar.palette.highlightColor
    }
}
