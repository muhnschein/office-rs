// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../home"

BackgroundItem {
    id: button

    property string kind
    property bool chosen
    property alias text: label.text

    height: content.height + 2 * Theme.paddingLarge
    highlighted: down || chosen

    Rectangle {
        anchors.fill: parent
        visible: !button.highlighted
        color: Theme.rgba(Theme.primaryColor, Theme.highlightBackgroundOpacity / 3)
    }
    Column {
        id: content

        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        spacing: Theme.paddingMedium

        Sign {
            anchors.horizontalCenter: parent.horizontalCenter
            name: button.kind ? button.kind + "-large" : ""
            size: 2 * Math.round(Theme.iconSizeLarge / 56) * 28
            highlighted: button.highlighted
        }
        Label {
            id: label

            x: Theme.paddingSmall
            width: parent.width - 2 * x
            horizontalAlignment: Text.AlignHCenter
            truncationMode: TruncationMode.Fade
            font.pixelSize: Theme.fontSizeExtraSmall
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: Theme.fontSizeTiny
            highlighted: button.highlighted
        }
    }
}
