// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "FileText.js" as FileText
import "GridName.js" as GridName

Item {
    id: tile

    property var file: ({ path: "", fileName: "", kind: "", seen: 0, presence: "here", picture: "", selected: false })
    property date now: new Date()
    property bool touched
    property real gap
    property real wide: width
    property int row
    property int column
    property Item fonts
    readonly property bool lit: touched || file.selected

    signal chosen

    FilePicture {
        id: picture

        x: tile.gap + Math.round(tile.column * tile.wide) - tile.column * tile.width
        y: tile.gap
        width: Math.round((tile.column + 1) * tile.wide) - Math.round(tile.column * tile.wide) - 2 * tile.gap
        height: tile.width - 2 * tile.gap
        shaded: true
        source: tile.file.picture
        kind: tile.file.kind
        dimmed: FileText.isMissing(tile.file)
        highlighted: tile.lit
    }
    SelectionFrame {
        anchors.fill: picture
        visible: tile.file.selected
    }
    Label {
        id: name

        readonly property string whole: tile.file.fileName

        objectName: "name"
        anchors {
            top: picture.bottom
            topMargin: Theme.paddingSmall / 2
            horizontalCenter: picture.horizontalCenter
        }
        width: picture.width - Theme.paddingSmall
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.NoWrap
        textFormat: Text.PlainText
        font.pixelSize: Theme.fontSizeExtraSmall
        highlighted: tile.lit
        text: tile.fonts ? GridName.lines(whole, width, tile.fonts.nameWidth).join("\n") : ""
    }
    Label {
        objectName: "description"
        anchors {
            top: name.bottom
            horizontalCenter: picture.horizontalCenter
        }
        width: name.width
        horizontalAlignment: Text.AlignHCenter
        truncationMode: TruncationMode.Elide
        font.pixelSize: Theme.fontSizeTiny
        color: tile.touched ? Theme.secondaryHighlightColor : Theme.secondaryColor
        text: FileText.shortLine(tile.file, tile.now)
    }
}
