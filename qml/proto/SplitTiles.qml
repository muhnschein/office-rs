// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: split

    property alias prefix: above.prefix
    property alias grid: above.grid
    property alias columns: above.columns
    property alias rows: above.rows
    property alias tileSize: above.tileSize
    property alias lastWidth: above.lastWidth
    property real cut
    property real gap
    property bool prepared
    property real viewX
    property real viewY
    property real viewWidth
    property real viewHeight
    readonly property real fullHeight: rows * tileSize

    function belowGap(y) {
        return y >= cut + gap
    }

    function toPage(y) {
        return y < cut ? y : y + gap
    }

    function toDocument(y) {
        return y < cut ? y : Math.max(cut, y - gap)
    }

    Item {
        width: split.width
        height: split.gap > 0 ? split.cut : split.fullHeight
        clip: true

        TileLayer {
            id: above

            firstColumn: Math.floor(split.viewX / tileSize) - 1
            lastColumn: Math.floor((split.viewX + split.viewWidth) / tileSize) + 1
            firstRow: Math.floor(split.viewY / tileSize) - 1
            lastRow: Math.floor((split.viewY + split.viewHeight) / tileSize) + 1
        }
    }

    Item {
        y: split.cut + split.gap
        width: split.width
        height: split.fullHeight - split.cut
        clip: true
        visible: split.gap > 0

        TileLayer {
            readonly property real shown: split.viewY - split.gap

            y: -split.cut
            prefix: above.prefix
            grid: above.grid
            columns: above.columns
            rows: split.prepared ? above.rows : 0
            tileSize: above.tileSize
            lastWidth: above.lastWidth
            firstColumn: above.firstColumn
            lastColumn: above.lastColumn
            firstRow: Math.floor(Math.max(split.cut, shown) / tileSize)
            lastRow: Math.floor((split.viewY + split.viewHeight) / tileSize)
        }
    }
}
