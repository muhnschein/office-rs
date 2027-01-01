// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: choice

    property alias label: name.text
    property string value
    property string swatch
    property real inset: Theme.horizontalPageMargin

    height: Theme.itemSizeSmall
    Accessible.role: Accessible.Button
    Accessible.name: value.length > 0 ? label + ", " + value : label

    Column {
        anchors.verticalCenter: parent.verticalCenter
        x: choice.inset
        width: parent.width - x
        opacity: choice.enabled ? 1 : Theme.opacityLow

        Label {
            id: name

            width: parent.width
            font.pixelSize: Theme.fontSizeExtraSmall
            color: choice.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
            truncationMode: TruncationMode.Fade
        }
        Label {
            width: parent.width
            font.pixelSize: Theme.fontSizeSmall
            color: Theme.highlightColor
            textFormat: Text.PlainText
            truncationMode: TruncationMode.Fade
            text: choice.value

            Swatch {
                anchors.verticalCenter: parent.verticalCenter
                fill: choice.swatch
            }
        }
    }
}
