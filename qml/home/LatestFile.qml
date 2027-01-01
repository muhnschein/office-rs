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
    property bool half
    readonly property real side: Math.round(width / 3 - Theme.paddingMedium)
    readonly property bool present: Recent.count > 0
    readonly property bool selected: file.selected === true

    signal chosen(string path, string fileName)

    function line(place) {
        return present ? FileText.longLine(file, now, place) : ""
    }

    objectName: "latest"
    visible: present
    implicitHeight: Math.max(side, texts.height)
    onClicked: chosen(file.path, file.fileName)
    onPressAndHold: drag.begin(latest, 0, mouse.x, mouse.y)
    onPositionChanged: drag.move(latest, mouse.x, mouse.y)
    onReleased: drag.letGo(latest)
    onCanceled: drag.letGo(latest)

    BarBackground {
        id: band

        anchors.bottom: parent.bottom
        visible: latest.half
        width: parent.width
        height: visible ? texts.height + 2 * Theme.paddingLarge : 0
    }
    FilePicture {
        id: picture

        y: latest.half ? 0 : Math.round((parent.height - height) / 2)
        width: latest.half ? parent.width : latest.side
        height: latest.half ? band.y : latest.side
        shaded: !latest.half
        source: latest.file.picture || ""
        kind: latest.file.kind || ""
        dimmed: FileText.isMissing(latest.file)
        highlighted: latest.highlighted || latest.selected
    }
    Column {
        id: texts

        x: latest.half ? Theme.horizontalPageMargin : latest.side + Theme.paddingLarge
        y: latest.half ? band.y + Theme.paddingLarge : Math.round((parent.height - height) / 2)
        width: parent.width - x - Theme.horizontalPageMargin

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
            wrapMode: Text.Wrap
            maximumLineCount: 3
            textFormat: Text.PlainText
            font.pixelSize: Theme.fontSizeSmall
            highlighted: latest.highlighted || latest.selected
            text: latest.line(place.elidedText)
        }
        Label {
            objectName: "folder"
            visible: text !== ""
            width: parent.width
            truncationMode: TruncationMode.Fade
            textFormat: Text.PlainText
            font.pixelSize: Theme.fontSizeExtraSmall
            color: latest.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
            text: FileText.folders(latest.file).join(" \u203a ")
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
        elideWidth: Math.max(Math.min(1.5 * texts.width - bare.advanceWidth, texts.width - 0.65 * bare.advanceWidth), texts.width / 2)
        text: latest.file.place || ""
    }
    SelectionFrame {
        anchors.fill: latest.half ? parent : picture
        visible: latest.selected
    }
}
