// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: row

    property alias sign: sign.name
    property alias text: label.text

    height: Theme.itemSizeSmall

    Sign {
        id: sign

        anchors {
            left: parent.left
            leftMargin: Theme.horizontalPageMargin
            verticalCenter: parent.verticalCenter
        }
        highlighted: row.highlighted
    }
    Label {
        id: label

        anchors {
            left: sign.right
            leftMargin: Theme.paddingLarge
            right: parent.right
            rightMargin: Theme.horizontalPageMargin
            verticalCenter: parent.verticalCenter
        }
        truncationMode: TruncationMode.Fade
    }
}
