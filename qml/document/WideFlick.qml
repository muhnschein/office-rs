// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

SilicaFlickable {
    readonly property bool atFirstColumn: contentX <= 0
    property real startX
    property real startY
    property real seenY
    property real pressX
    property bool leftwards
    property int locked: Flickable.HorizontalAndVerticalFlick

    function press(x) {
        locked = Flickable.HorizontalAndVerticalFlick
        leftwards = false
        pressX = x
    }

    function steer(x) {
        leftwards = x < pressX
    }

    function lock(x, y) {
        if (!dragging || locked !== Flickable.HorizontalAndVerticalFlick)
            return
        var across = Math.abs(x - startX)
        var down = Math.abs(y - startY)
        if (Math.max(across, down) < Theme.startDragDistance)
            return
        if (across < down * 0.45) {
            locked = Flickable.VerticalFlick
            contentX = startX
        } else if (down < across * 0.45) {
            locked = Flickable.HorizontalFlick
        }
    }

    clip: true
    quickScroll: false
    boundsBehavior: Flickable.StopAtBounds
    flickableDirection: atFirstColumn && !moving && !leftwards ? Flickable.VerticalFlick : locked
    pixelAligned: true
    onContentXChanged: lock(contentX, contentY)
    onContentYChanged: {
        lock(contentX, seenY)
        seenY = contentY
    }
    onDraggingChanged: {
        startX = contentX
        startY = contentY
    }
    onMovementEnded: {
        leftwards = false
        locked = Flickable.HorizontalAndVerticalFlick
    }
}
