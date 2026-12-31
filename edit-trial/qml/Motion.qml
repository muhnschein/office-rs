// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: motion

    property Item flick
    property Item paper
    property Item fold
    property real offset
    property real room: flick.height
    property bool open
    property real reserved
    property real next: -1
    property real base

    function openAt(cut) {
        if (open && Math.abs(cut - paper.cut) < 1) {
            next = -1
            return
        }
        if (paper.gap > 0) {
            next = cut
            if (open)
                shut(cut > paper.cut)
            return
        }
        begin(cut)
    }

    function begin(cut) {
        next = -1
        paper.cut = cut
        base = flick.contentY
        reserved = fold.fullHeight
        open = true
        var bottom = offset + cut + fold.fullHeight + Theme.paddingLarge
        run(fold.fullHeight, Math.max(flick.contentY, bottom - room))
    }

    function close() {
        next = -1
        if (open)
            shut(false)
    }

    function shut(keepBelow) {
        open = false
        var hidden = Math.max(0, Math.min(paper.gap, flick.contentY - offset - paper.cut))
        run(0, Math.max(0, flick.contentY - (keepBelow ? paper.gap : hidden)))
    }

    function run(gapTo, contentTo) {
        animation.stop()
        gapAnimation.to = gapTo
        contentAnimation.to = contentTo
        animation.start()
    }

    ParallelAnimation {
        id: animation

        onStopped: {
            if (motion.open || motion.paper.gap > 0)
                return
            motion.reserved = 0
            if (motion.next >= 0)
                motion.begin(motion.next)
        }

        NumberAnimation {
            id: gapAnimation

            target: motion.paper
            property: "gap"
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
