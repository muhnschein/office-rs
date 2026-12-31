// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "FileText.js" as FileText

BackgroundItem {
    id: latest

    property var file: Recent.latest
    property date now: new Date()
    property Item drag
    readonly property bool present: Recent.count > 0
    readonly property bool selected: file.selected === true

    signal chosen(string path, string fileName)

    function line(place) {
        return present ? FileText.longLine(file, now, place) : ""
    }

    objectName: "latest"
    visible: present
    implicitHeight: Math.round(width * 0.36) + band.height
    onClicked: chosen(file.path, file.fileName)
    onPressAndHold: drag.begin(latest, 0, mouse.x, mouse.y)
    onPositionChanged: drag.move(latest, mouse.x, mouse.y)
    onReleased: drag.letGo(latest)
    onCanceled: drag.letGo(latest)

    FilePicture {
        width: parent.width
        height: parent.height - band.height
        source: latest.file.picture || ""
        kind: latest.file.kind || ""
        dimmed: FileText.isMissing(latest.file)
        highlighted: latest.highlighted || latest.selected
    }
    BarBackground {
        id: band

        anchors.bottom: parent.bottom
        width: parent.width
        height: texts.height + 2 * Theme.paddingLarge

        Column {
            id: texts

            x: Theme.horizontalPageMargin
            width: parent.width - 2 * x
            anchors.verticalCenter: parent.verticalCenter

            Label {
                objectName: "name"
                width: parent.width
                truncationMode: TruncationMode.Fade
                textFormat: Text.PlainText
                font.pixelSize: Theme.fontSizeLarge
                font.family: Theme.fontFamilyHeading
                highlighted: latest.highlighted || latest.selected
                text: latest.file.fileName || ""
            }
            Label {
                objectName: "description"
                width: parent.width
                truncationMode: TruncationMode.Fade
                textFormat: Text.PlainText
                font.pixelSize: Theme.fontSizeSmall
                highlighted: latest.highlighted || latest.selected
                text: latest.line(place.elidedText)
            }
            Label {
                objectName: "unsavedLine"
                visible: latest.file.unsaved === true
                width: parent.width
                truncationMode: TruncationMode.Fade
                font.pixelSize: Theme.fontSizeSmall
                color: Theme.highlightColor
                text: qsTrId("office-home-unsaved")
            }
        }
    }
    TextMetrics {
        id: bare

        font.pixelSize: Theme.fontSizeSmall
        font.family: Theme.fontFamily
        text: latest.line("")
    }
    TextMetrics {
        id: place

        font: bare.font
        elide: Text.ElideRight
        elideWidth: Math.max(0, texts.width - Math.ceil(bare.advanceWidth) - 1)
        text: latest.file.place || ""
    }
    SelectionFrame {
        anchors.fill: parent
        visible: latest.selected
    }
}
