// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: home

    clip: true

    HighlightImage {
        x: -Math.round(home.width / 9)
        y: Math.round(home.height * 0.235)
        width: Math.round(home.width * 1.28)
        height: Math.round(width * 1274 / 1090)
        sourceSize.width: width
        sourceSize.height: height
        source: "../icons/alcedo.svg"
        color: Theme.highlightColor
        opacity: Theme.opacityHigh
    }
    Label {
        anchors {
            top: parent.top
            right: parent.right
            margins: Theme.paddingLarge
        }
        color: Theme.highlightColor
        //% "Alcedo"
        text: qsTrId("office-app-name")
    }
}
