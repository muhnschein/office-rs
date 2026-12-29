// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "Selection.js" as Selection

Item {
    id: drag

    property Item view
    property real bottomInset
    property Item holder
    property var range: null
    property var before: ({})
    property point heldAt
    property point finger
    property bool moved
    readonly property real speed: holder && view && moved && finger.x >= 0
                                  ? Selection.autoScroll(finger.y, 0, view.height - bottomInset,
                                                         Theme.itemSizeMedium, Theme.paddingLarge)
                                  : 0

    function begin(item, place, x, y) {
        var paths = Recent.selectedPaths()
        var was = {}
        for (var i = 0; i < paths.length; ++i)
            was[paths[i]] = true
        before = was
        range = Selection.dragStart(place, was[Recent.pathAt(place)] === true)
        item.preventStealing = true
        holder = item
        heldAt = view.mapFromItem(item, x, y)
        finger = heldAt
        moved = false
        reach(place)
    }

    function move(item, x, y) {
        if (holder !== item)
            return
        finger = view.mapFromItem(holder, x, y)
        if (Math.abs(finger.x - heldAt.x) + Math.abs(finger.y - heldAt.y) > Theme.startDragDistance)
            moved = true
        follow()
    }

    function letGo(item) {
        if (holder === item)
            end()
    }

    function end() {
        if (holder)
            holder.preventStealing = false
        range = null
        before = {}
        holder = null
        if (moved && view)
            view.noteRow()
    }

    function follow() {
        var place = view.placeAt(finger.x, finger.y)
        if (place >= 0)
            reach(place)
    }

    function reach(place) {
        var step = Selection.dragTo(range, place, function(i) { return drag.before[Recent.pathAt(i)] === true })
        range = step.drag
        for (var i = 0; i < step.flips.length; ++i)
            Recent.toggle(Recent.pathAt(step.flips[i]))
    }

    onHolderChanged: {
        if (!holder && range)
            end()
    }

    Timer {
        interval: 16
        repeat: true
        running: drag.speed !== 0
        onTriggered: {
            var top = drag.view.originY
            var bottom = Math.max(top, top + drag.view.contentHeight - drag.view.height)
            var y = Math.max(top, Math.min(bottom, drag.view.contentY + drag.speed))
            if (y !== drag.view.contentY) {
                drag.view.contentY = y
                drag.follow()
            }
        }
    }
}
