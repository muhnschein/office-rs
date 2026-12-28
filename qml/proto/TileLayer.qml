// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: layer

    property string prefix
    property bool grid
    property int columns: 1
    property int rows
    property real tileSize
    property real lastWidth: tileSize
    property int firstColumn
    property int lastColumn
    property int firstRow
    property int lastRow

    Repeater {
        model: layer.columns * layer.rows

        Image {
            readonly property int column: index % layer.columns
            readonly property int row: Math.floor(index / layer.columns)
            readonly property bool near: column >= layer.firstColumn && column <= layer.lastColumn
                                         && row >= layer.firstRow && row <= layer.lastRow

            x: column * layer.tileSize
            y: row * layer.tileSize
            width: column === layer.columns - 1 ? layer.lastWidth : layer.tileSize
            height: layer.tileSize
            smooth: false
            asynchronous: true
            visible: near
            source: !near ? "" : Qt.resolvedUrl("img/" + layer.prefix + "-"
                                                + (layer.grid ? column + "-" + row : row) + ".png")
        }
    }
}
