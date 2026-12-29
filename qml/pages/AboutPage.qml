// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

Page {
    id: page

    readonly property string sourceUrl: "https://github.com/muhnschein/office-rs"
    readonly property string appLine: qsTrId("office-app-name") + " " + App.version

    function reportProblem() {
        Clipboard.text = [appLine, App.osName()].filter(function (line) { return line.length > 0 }).join("\n")
        Qt.openUrlExternally(sourceUrl + "/issues")
    }

    allowedOrientations: Orientation.All

    SilicaFlickable {
        id: flickable

        anchors.fill: parent
        contentHeight: column.height + Theme.paddingLarge

        Image {
            id: bird

            readonly property real shape: 1080 / 1130
            readonly property real overlap: page.isPortrait ? width * 0.085 : 0

            objectName: "aboutPicture"
            anchors.right: parent.right
            y: page.isPortrait ? header.height - overlap : flickable.contentY + (page.height - height) / 2
            width: page.isPortrait ? page.width : Math.min(page.width / 2, page.height * shape)
            height: width / shape
            source: "../images/kingfisher.png"
            sourceSize.width: Screen.width
            asynchronous: true
            opacity: status === Image.Ready ? 1 : 0

            Behavior on opacity { FadeAnimation { } }
        }

        Column {
            id: column

            width: page.isPortrait ? page.width : page.width - bird.width

            PageHeader {
                id: header

                //% "About"
                title: qsTrId("office-about-title")
            }

            Item {
                width: 1
                height: page.isPortrait ? bird.height - bird.overlap : 0
            }

            Label {
                objectName: "appVersion"
                anchors.horizontalCenter: parent.horizontalCenter
                text: page.appLine
                font.pixelSize: Theme.fontSizeLarge
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                topPadding: Theme.paddingLarge
                bottomPadding: Theme.paddingLarge
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                //% "An office suite for Sailfish OS."
                text: qsTrId("office-about-tagline")
            }

            SectionHeader {
                //% "Good to know"
                text: qsTrId("office-about-hint-title")
            }

            Label {
                objectName: "hint"
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                bottomPadding: Theme.paddingLarge
                wrapMode: Text.Wrap
                color: Theme.highlightColor
                //% "Hold your finger on a word, or tap a cell: the tools open right there."
                text: qsTrId("office-about-hint")
            }

            ValueButton {
                objectName: "sourceEntry"
                width: parent.width
                //% "Source code and licence"
                label: qsTrId("office-about-source")
                //% "Kirjo is free software under the LGPL-2.1."
                description: qsTrId("office-about-source-description")
                onClicked: Qt.openUrlExternally(page.sourceUrl)
            }

            ValueButton {
                objectName: "partsEntry"
                width: parent.width
                //% "Parts made by others"
                label: qsTrId("office-about-parts")
                //% "Their names and licences"
                description: qsTrId("office-about-parts-description")
                onClicked: pageStack.push(Qt.resolvedUrl("PartsPage.qml"))
            }

            ValueButton {
                objectName: "privacyEntry"
                width: parent.width
                //% "Privacy"
                label: qsTrId("office-about-privacy")
                //% "Kirjo collects nothing about you."
                description: qsTrId("office-about-privacy-description")
                onClicked: Qt.openUrlExternally(page.sourceUrl + "/blob/main/PRIVACY.md")
            }

            ValueButton {
                objectName: "reportEntry"
                width: parent.width
                //% "Report a problem"
                label: qsTrId("office-about-report")
                //% "The versions are copied for your report."
                description: qsTrId("office-about-report-description")
                onClicked: page.reportProblem()
            }
        }

        VerticalScrollDecorator { }
    }
}
