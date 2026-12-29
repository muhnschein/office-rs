// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: motion

    property Item flick
    property real offset
    property real paperHeight
    property real fullSize
    property real at
    property real size
    property real reserved
    property bool open
    property real next: -1
    property real inset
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

    function openAt(cut) {
        if (open && Math.abs(cut - at) < 1)
            return
        if (size > 0) {
            next = cut
            if (open)
                shut(cut > at)
            return
        }
        begin(cut)
    }

    function begin(cut) {
        next = -1
        at = cut
        reserved = fullSize
        open = true
        run(fullSize, Math.max(flick.contentY, lowestView()))
    }

    function lowestView() {
        return offset + at + fullSize + Theme.paddingLarge - room
    }

    function moveTo(cut) {
        if (next >= 0)
            next = cut
        if (!open || Math.abs(cut - at) < 1)
            return
        at = cut
        var target = Math.max(0, lowestView(), Math.min(flick.contentY, offset + at - inset))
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
    }

    function shut(keepBelow) {
        open = false
        var hidden = Math.max(0, Math.min(size, flick.contentY - offset - at))
        var last = Math.max(0, offset + paperHeight - flick.height)
        var target = flick.contentY - (keepBelow ? size : hidden)
        run(0, Math.max(0, Math.min(last, target)))
    }

    function run(sizeTo, contentTo) {
        animation.stop()
        sizeAnimation.to = sizeTo
        contentAnimation.to = contentTo
        animation.start()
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
