// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: more

    objectName: "more"
    height: Theme.itemSizeSmall
    Accessible.role: Accessible.Button
    Accessible.name: word.text

    Label {
        id: word

        anchors.centerIn: parent
        color: more.highlighted ? Theme.highlightColor : Theme.primaryColor
        //% "More"
        text: qsTrId("office-text-more")
    }
}
