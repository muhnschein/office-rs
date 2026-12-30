// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

Column {
    id: files

    property Item cells
    property Item drag
    property date now: new Date()
    property real headingX
    property real headingWidth: width
    readonly property int count: Recent.unsaved.length
    readonly property var none: ({ path: "", fileName: "", kind: "", seen: 0, presence: "here", picture: "", selected: false })

    signal chosen(string path, string fileName)

    function placeAt(item, x, y) {
        var at = mapFromItem(item, x, y)
        var tile = visible ? tiles.childAt(at.x - tiles.x, at.y - tiles.y) : null
        return tile ? tile.place : -1
    }

    objectName: "unsaved"
    visible: count > 0

    SectionHeader {
        x: files.headingX + Theme.horizontalPageMargin
        width: files.headingWidth - 2 * Theme.horizontalPageMargin
        //% "Not saved yet"
        text: qsTrId("office-home-unsaved")
    }
    Item {
        id: tiles

        readonly property int columns: files.cells ? files.cells.columns : 1
        readonly property real cellWidth: files.cells ? files.cells.cellWidth : 0
        readonly property real cellHeight: files.cells ? files.cells.cellHeight : 0

        objectName: "tiles"
        width: columns * cellWidth
        height: Math.ceil(files.count / columns) * cellHeight

        Repeater {
            model: files.count

            FileTile {
                x: column * tiles.cellWidth
                y: Math.floor(index / tiles.columns) * tiles.cellHeight
                width: tiles.cellWidth
                height: tiles.cellHeight
                gap: files.cells ? files.cells.gap : 0
                wide: files.cells ? files.cells.width / files.cells.columns : 0
                column: index % tiles.columns
                fonts: files.cells
                file: Recent.unsaved[index] || files.none
                place: index + 1
                now: files.now
                drag: files.drag
                onChosen: files.chosen(path, fileName)
            }
        }
    }
}
