// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

SilicaFlickable {
    readonly property bool atFirstColumn: contentX <= 0
    readonly property bool leavesPull: pulled && contentY <= 0
    property real startX
    property real startY
    property real seenY
    property bool leftwards
    property bool pulled
    property int locked: Flickable.HorizontalAndVerticalFlick

    function steer(dx, dy) {
        if (!dragging && dx === 0 && dy === 0)
            locked = Flickable.HorizontalAndVerticalFlick
        leftwards = dx < 0
        pulled = dy > 0 && Math.abs(dx) < dy * 0.45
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
    quickScroll: true
    flickableDirection: !moving && (atFirstColumn && !leftwards || leavesPull) ? Flickable.VerticalFlick : locked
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
        pulled = false
        locked = Flickable.HorizontalAndVerticalFlick
    }
}
