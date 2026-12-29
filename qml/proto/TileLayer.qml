// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: tileLayer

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
        model: tileLayer.columns * tileLayer.rows

        Image {
            readonly property int column: index % tileLayer.columns
            readonly property int row: Math.floor(index / tileLayer.columns)
            readonly property bool near: column >= tileLayer.firstColumn && column <= tileLayer.lastColumn
                                         && row >= tileLayer.firstRow && row <= tileLayer.lastRow

            x: column * tileLayer.tileSize
            y: row * tileLayer.tileSize
            width: column === tileLayer.columns - 1 ? tileLayer.lastWidth : tileLayer.tileSize
            height: tileLayer.tileSize
            smooth: false
            asynchronous: true
            onStatusChanged: {
                if (status === Image.Ready || status === Image.Error)
                    console.log("PROTO tile " + source.toString().split("/").pop() + (status === Image.Ready ? " ready" : " failed"))
            }
            visible: near
            source: !near ? "" : "img/" + tileLayer.prefix + "-" + (tileLayer.grid ? column + "-" + row : row) + ".png"
        }
    }
}
