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

    function start(item, finger, line) {
        var screen = window._rotatingItem
        var at = item.mapToItem(screen, finger.x, finger.y)
        var top = item.mapToItem(screen, line.x, line.y).y
        lifted = liftFor(at.y, line.height)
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
        var step = factor * line.height
        lifted = Math.max(lifted, liftFor(at.y, line.height))
        if (top < Theme.paddingLarge)
            before = Math.max(0, before - step)
        else if (top + step + Theme.paddingMedium > bottom)
            before = Math.min(bottom, before + step)
        put(at.x, before)
        return screen.mapToItem(item, at.x, at.y)
    }

    function liftFor(y, height) {
        return Math.min((height + distance) / 2, (y - Theme.paddingLarge) / factor - height / 2)
    }

    function put(x, y) {
        var at = window._rotatingItem.mapToItem(window.contentItem.parent, x, y)
        lens.origin.x = at.x
        lens.origin.y = at.y
    }

    StateGroup {
        states: State {
            when: enlarger.active && enlarger.ready

            PropertyChanges {
                target: enlarger.lens
                xScale: enlarger.factor
                yScale: enlarger.factor
            }
        }
    }
}
