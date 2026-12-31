// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: more

    objectName: "more"
    height: Theme.itemSizeSmall
    Accessible.role: Accessible.Button
    //% "More"
    Accessible.name: qsTrId("office-text-more")

    Sign {
        anchors.centerIn: parent
        source: "../icons/more.svg"
        highlighted: more.highlighted
    }
}
