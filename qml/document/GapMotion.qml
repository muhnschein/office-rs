// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: motion

    property Item flick
    property real paperHeight
    property real fullSize
    property real lift
    property real zoom: 1
    property real cut
    readonly property real at: cut * zoom
    property real size
    property real reserved
    property bool open
    property real next: -1
    property real inset
    property real backTo
    property real room: flick ? flick.height : 0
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
        if (lift < 0)
            backTo = flick.contentY <= -lift ? flick.contentY : 0
        cut = place / zoom
        reserved = fullSize
        open = true
        run(fullSize, inSight())
    }

    function inSight() {
        return Math.max(0, flick.contentY + lift, lowestView())
    }

    function follow(place, seen, below) {
        arrive()
        if (!open || Math.abs(place - at) > room / 2) {
            openAt(place)
            return
        }
        var stay = flick.contentY - (below ? size : 0)
        var along = Math.min(flick.contentY + place - at, seen)
        cut = place / zoom
        flick.contentY = Math.max(0, seen === undefined ? stay : along)
        flick.contentY = inSight()
    }

    function keepInSight() {
        if (open && !moving)
            flick.contentY = Math.max(0, flick.contentY, lowestView())
    }

    function lowestView() {
        return at + fullSize + Theme.paddingLarge - room
    }

    function moveTo(place) {
        if (next >= 0)
            next = place
        if (!open || Math.abs(place - at) < 1)
            return
        cut = place / zoom
        show()
    }

    function show() {
        if (!open)
            return
        var target = Math.max(0, lowestView(), Math.min(flick.contentY, at - inset))
        if (moving)
            run(fullSize, target)
        else
            flick.contentY = target
    }

    function close(keepBelow) {
        next = -1
        if (open)
            shut(!!keepBelow)
    }

    function reset() {
        open = false
        next = -1
        animation.stop()
        size = 0
        reserved = 0
        backTo = 0
    }

    function arrive() {
        while (animation.running)
            animation.complete()
    }

    function shut(keepBelow) {
        open = false
        var hidden = Math.max(0, Math.min(size, flick.contentY - at))
        var last = Math.max(0, paperHeight - (lift === 0 ? flick.height : room))
        var kept = flick.contentY - (keepBelow ? size : hidden)
        var place = kept > 0 ? kept + lift : lift > 0 && next < 0 ? backTo : 0
        run(0, Math.max(0, Math.min(last, place)))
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
        run(fullSize, moving ? Math.max(contentAnimation.to, lowestView()) : inSight())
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
