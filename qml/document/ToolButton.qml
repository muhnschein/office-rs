// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    property alias icon: picture.source
    property alias text: label.text

    height: Theme.itemSizeMedium

    Column {
        anchors.centerIn: parent

        Icon {
            id: picture

            anchors.horizontalCenter: parent.horizontalCenter
        }
        Label {
            id: label

            anchors.horizontalCenter: parent.horizontalCenter
            font.pixelSize: Theme.fontSizeExtraSmall
        }
    }
}
