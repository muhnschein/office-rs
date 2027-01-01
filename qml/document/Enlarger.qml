// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: enlarger

    property var window
    property bool active
    readonly property real factor: 2
    readonly property real distance: Theme.itemSizeSmall / 2
    readonly property var lens: window && window._contentScale || null
    readonly property bool ready: !!lens && !!window._rotatingItem
    readonly property bool settling: !!lens && lens.animationRunning
    property real lifted
    property real takenAt
    property int brink
    property real seenAt

    function start(item, finger, line) {
        var screen = window._rotatingItem
        var at = item.mapToItem(screen, finger.x, finger.y)
        var top = item.mapToItem(screen, line.x, line.y).y
        lifted = liftFor(at.y, line.height)
        takenAt = at.y
        brink = 0
        seenAt = at.y
        var below = top + line.height + distance
        var highest = (factor - 1) * line.height + distance + Theme.paddingLarge
        put(at.x, top < highest ? factor * top - Theme.paddingLarge : below)
    }

    function follow(item, finger, line) {
        var screen = window._rotatingItem
        var at = item.mapToItem(screen, finger.x, finger.y)
        var top = item.mapToItem(screen, line.x, line.y).y
        var bottom = screen.height - window.pageStack.panelSize
        var before = window.contentItem.parent.mapToItem(screen, lens.origin.x, lens.origin.y).y
        brink = brinkAt(at.y, bottom)
        lifted = Math.max(lifted, liftFor(at.y, line.height))
        if (top < Theme.paddingLarge)
            before = Math.max(0, before - factor * line.height)
        else if (brink > 0)
            before += Math.min((bottom - before) * wayToEdge(seenAt, at.y, bottom), roomAbove(top))
        seenAt = at.y
        put(at.x, before)
        return screen.mapToItem(item, at.x, at.y)
    }

    function brinkAt(y, bottom) {
        if (Math.abs(y - takenAt) <= Theme.startDragDistance)
            return 0
        if (y < takenAt)
            return y < Theme.itemSizeLarge ? -1 : 0
        return y > bottom - Theme.itemSizeLarge ? 1 : 0
    }

    function roomAbove(top) {
        return Math.max(0, top - 2 * Theme.paddingLarge) / (factor - 1)
    }

    function wayToEdge(from, to, bottom) {
        var end = bottom - 2 * Theme.paddingLarge
        var start = Math.max(from, bottom - Theme.itemSizeLarge)
        if (to >= end)
            return 1
        return to > start ? (to - start) / (end - start) : 0
    }

    function liftFor(y, height) {
        return Math.min((height + distance) / 2, (y - Theme.paddingLarge) / factor - height / 2)
    }

    function put(x, y) {
        var at = window._rotatingItem.mapToItem(window.contentItem.parent, x, y)
        lens.origin.x = at.x
        lens.origin.y = at.y
    }

    function grow(size) {
        if (!ready)
            return
        lens.xScale = size
        lens.yScale = size
    }

    onActiveChanged: grow(active ? factor : 1)
    Component.onDestruction: if (active) grow(1)
}
