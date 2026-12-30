// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: button

    property alias sign: picture.source
    property alias name: label.text
    property bool beside: true
    readonly property real wanted: picture.width + Theme.paddingMedium + full.width + 2 * Theme.paddingMedium

    height: beside ? Theme.itemSizeSmall : Theme.itemSizeMedium
    Accessible.role: Accessible.Button
    Accessible.name: name

    TextMetrics {
        id: full

        font.pixelSize: Theme.fontSizeSmall
        font.family: label.font.family
        text: label.text
    }
    Sign {
        id: picture

        x: button.beside ? (button.width - button.wanted) / 2 + Theme.paddingMedium : (button.width - width) / 2
        y: button.beside ? (button.height - height) / 2 : (button.height - height - label.height) / 2
        highlighted: button.highlighted
    }
    Label {
        id: label

        x: button.beside ? picture.x + picture.width + Theme.paddingMedium : (button.width - width) / 2
        y: button.beside ? (button.height - height) / 2 : picture.y + picture.height
        width: button.beside ? implicitWidth : Math.min(implicitWidth, button.width)
        font.pixelSize: button.beside ? Theme.fontSizeSmall : Theme.fontSizeExtraSmall
        truncationMode: TruncationMode.Fade
    }
}
