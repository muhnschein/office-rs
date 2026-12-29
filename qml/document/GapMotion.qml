// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: motion

    property Item flick
    property real offset
    property real paperHeight
    property real fullSize
    property real viewHeight: flick ? flick.height : 0
    property real lift
    property real zoom: 1
    property real cut
    readonly property real at: cut * zoom
    property real size
    property real reserved
    property bool open
    property real next: -1
    readonly property bool moving: animation.running

    function toView(y) {
        return y < at ? y : y + size
    }

    function toPaper(y) {
        return y < at ? y : Math.max(at, y - size)
    }

    function covers(y) {
        return y >= at && y < at + size
    }

    function openAt(place) {
        if (open && Math.abs(place - at) < 1)
            return
        if (size > 0) {
            next = place
            if (open)
                shut(place > at)
            return
        }
        begin(place)
    }

    function begin(place) {
        next = -1
        cut = place / zoom
        reserved = fullSize
        open = true
        run(fullSize, inSight())
    }

    function inSight() {
        return Math.max(0, flick.contentY + lift, offset + at + fullSize + Theme.paddingLarge - viewHeight)
    }

    function follow(place) {
        arrive()
        if (!open || Math.abs(place - at) > viewHeight / 2) {
            openAt(place)
            return
        }
        var by = place - at
        cut = place / zoom
        flick.contentY = Math.max(0, flick.contentY + by)
        flick.contentY = inSight()
    }

    function keepInSight() {
        if (open && !moving)
            flick.contentY = inSight()
    }

    function close() {
        next = -1
        if (open)
            shut(false)
    }

    function reset() {
        open = false
        next = -1
        animation.stop()
        size = 0
        reserved = 0
    }

    function arrive() {
        while (animation.running)
            animation.complete()
    }

    function shut(keepBelow) {
        open = false
        var hidden = Math.max(0, Math.min(size, flick.contentY - offset - at))
        var last = Math.max(0, offset + paperHeight - viewHeight)
        var target = flick.contentY + lift - (keepBelow ? size : hidden)
        run(0, Math.max(0, Math.min(last, target)))
    }

    function run(sizeTo, contentTo) {
        animation.stop()
        sizeAnimation.to = sizeTo
        contentAnimation.to = contentTo
        animation.start()
    }

    onFullSizeChanged: {
        if (!open)
            return
        reserved = fullSize
        run(fullSize, inSight())
    }

    ParallelAnimation {
        id: animation

        onStopped: {
            if (motion.open || motion.size > 0)
                return
            motion.reserved = 0
            if (motion.next >= 0)
                motion.begin(motion.next)
        }

        NumberAnimation {
            id: sizeAnimation

            target: motion
            property: "size"
            duration: 200
            easing.type: Easing.InOutQuad
        }
        NumberAnimation {
            id: contentAnimation

            target: motion.flick
            property: "contentY"
            duration: 200
            easing.type: Easing.InOutQuad
        }
    }
}
