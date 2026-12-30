// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

SilicaGridView {
    id: grid

    property Item latest
    property Item drag
    property date now: new Date()
    property real room
    property int row: -1
    readonly property int columns: 3
    readonly property real gap: Theme.paddingSmall

    signal chosen(string path, string fileName)
    signal laid

    function placeAt(x, y) {
        if (latest && latest.present && latest.contains(latest.mapFromItem(grid, x, y)))
            return 0
        var row = indexAt(x + contentX, y + contentY)
        return row < 0 ? -1 : row + 1
    }

    function firstRow() {
        return atYBeginning ? -1 : indexAt(cellWidth / 2, contentY + cellHeight / 2)
    }

    function noteRow() {
        row = firstRow()
    }

    function nameWidth(text) {
        return nameFont.advanceWidth(text)
    }

    objectName: "recent"
    model: Recent
    cellWidth: Math.floor(width / columns)
    cellHeight: cellWidth + 2 * nameFont.lineSpacing + lineFont.lineSpacing + Theme.paddingLarge
    onMovementEnded: noteRow()
    onQuickScrollAnimatingChanged: if (!quickScrollAnimating) noteRow()
    onWidthChanged: showRow.restart()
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

    BackgroundItem {
        id: touch

        property int row: -1

        function tileAt(x, y) {
            return grid.itemAt(x + grid.contentX, y + grid.contentY)
        }

        function press(x, y) {
            var tile = tileAt(x, y)
            row = tile ? tile.row : -1
        }

        function tap(x, y) {
            var tile = tileAt(x, y)
            if (tile && tile.row === row)
                tile.chosen()
        }

        objectName: "touch"
        anchors.fill: parent
        z: -1
        highlightedColor: "transparent"
        onPressed: press(mouse.x, mouse.y)
        onClicked: tap(mouse.x, mouse.y)
        onPressAndHold: if (row >= 0) grid.drag.begin(touch, row + 1, mouse.x, mouse.y)
        onPositionChanged: grid.drag.move(touch, mouse.x, mouse.y)
        onReleased: grid.drag.letGo(touch)
        onCanceled: grid.drag.letGo(touch)
    }

    Timer {
        id: showRow

        interval: 0
        onTriggered: {
            if (grid.row >= 0)
                grid.positionViewAtIndex(grid.row, GridView.Beginning)
            grid.laid()
        }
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
