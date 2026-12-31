// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

SilicaGridView {
    id: grid

    property Item latest
    property Item unsaved
    readonly property int above: 1 + Recent.unsaved.length
    property Item drag
    property date now: new Date()
    property real room
    property int row: -1
    property bool atTop: true
    readonly property int columns: 3
    readonly property real gap: Theme.paddingSmall

    signal chosen(string path, string fileName)

    function placeAt(x, y) {
        if (latest && latest.present && latest.contains(latest.mapFromItem(grid, x, y)))
            return 0
        var place = unsaved ? unsaved.placeAt(grid, x, y) : -1
        var row = indexAt(x + contentX, y + contentY)
        return row < 0 ? place : row + above
    }

    function firstRow() {
        return atYBeginning ? -1 : indexAt(cellWidth / 2, contentY + cellHeight / 2)
    }

    function noteRow() {
        row = firstRow()
    }

    function show(wanted) {
        row = wanted
        if (row >= 0)
            positionViewAtIndex(row, GridView.Beginning)
    }

    function nameWidth(text) {
        return nameFont.advanceWidth(text)
    }

    objectName: "recent"
    model: Recent
    cellWidth: Math.floor(width / columns)
    cellHeight: cellWidth + 2 * nameFont.lineSpacing + lineFont.lineSpacing + Theme.paddingLarge
    onContentYChanged: atTop = contentY <= originY
    onOriginYChanged: if (atTop && !moving) contentY = originY
    onMovementEnded: noteRow()
    onQuickScrollAnimatingChanged: if (!quickScrollAnimating) noteRow()
    footer: Item {
        width: 1
        height: grid.room
    }
    remove: Transition {
        NumberAnimation { property: "opacity"; to: 0; duration: 200 }
    }
    displaced: Transition {
        NumberAnimation { properties: "x,y"; duration: 200; easing.type: Easing.InOutQuad }
    }
    delegate: FileTile {
        width: grid.cellWidth
        height: grid.cellHeight
        gap: grid.gap
        wide: grid.width / grid.columns
        row: index
        column: index % grid.columns
        fonts: grid
        file: model
        now: grid.now
        touched: touch.highlighted && touch.row === index
        onChosen: grid.chosen(file.path, file.fileName)
    }

    Connections {
        target: Recent
        onModelReset: grid.row = -1
    }

    TileTouch {
        id: touch

        objectName: "touch"
        drag: grid.drag
        above: grid.above
        tileAt: function(x, y) { return grid.itemAt(x + grid.contentX, y + grid.contentY) }
    }

    FontMetrics {
        id: nameFont

        font {
            family: Theme.fontFamily
            pixelSize: Theme.fontSizeExtraSmall
        }
    }
    FontMetrics {
        id: lineFont

        font {
            family: Theme.fontFamily
            pixelSize: Theme.fontSizeTiny
        }
    }
    VerticalScrollDecorator { }
}
