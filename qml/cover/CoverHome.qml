// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: home

    clip: true

    HighlightImage {
        objectName: "coverBird"
        anchors.bottom: parent.bottom
        width: parent.width
        height: Math.round(width * 1090 / 1000)
        sourceSize.width: width
        sourceSize.height: height
        source: Theme.colorScheme === Theme.DarkOnLight ? "../icons/alcedo-light.svg" : "../icons/alcedo.svg"
        color: Theme.highlightColor
    }
    Label {
        objectName: "coverName"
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
