// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQml.Models 2.2
import Sailfish.Silica 1.0
import "FileText.js" as FileText
import "GridName.js" as GridName

BackgroundItem {
    id: tile

    property var file: ({ path: "", fileName: "", kind: "", seen: 0, presence: "here", picture: "", selected: false })
    property int place
    property date now: new Date()
    property Item drag
    property real gap
    property real wide: width
    property int column
    property Item fonts
    readonly property bool lit: highlighted || file.selected
    readonly property bool held: !!drag && drag.holder === tile

    signal chosen(string path, string fileName)

    onClicked: chosen(file.path, file.fileName)
    onPressAndHold: drag.begin(tile, place, mouse.x, mouse.y)
    onPositionChanged: drag.move(tile, mouse.x, mouse.y)
    onReleased: drag.letGo(tile)
    onCanceled: drag.letGo(tile)
    onHeldChanged: DelegateModel.inPersistedItems = held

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
        color: tile.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
        text: FileText.shortLine(tile.file, tile.now)
    }
}
