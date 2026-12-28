// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0

Page {
    readonly property string sourceUrl: "https://github.com/muhnschein/office-rs"

    allowedOrientations: Orientation.All

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height + Theme.paddingLarge

        Column {
            id: column

            width: parent.width

            PageHeader {
                //% "About"
                title: qsTrId("office-about-title")
            }

            Label {
                objectName: "appVersion"
                anchors.horizontalCenter: parent.horizontalCenter
                bottomPadding: Theme.paddingLarge
                font.pixelSize: Theme.fontSizeLarge
                text: qsTrId("office-app-name") + " " + App.version
            }

            ValueButton {
                width: parent.width
                //% "Source code and licence"
                label: qsTrId("office-about-source")
                //% "office-rs is free software under the LGPL-2.1."
                description: qsTrId("office-about-source-description")
                onClicked: Qt.openUrlExternally(sourceUrl)
            }
        }

        VerticalScrollDecorator { }
    }
}
