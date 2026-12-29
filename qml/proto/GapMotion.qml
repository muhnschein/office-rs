// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: motion

    property Item flick
    property Item split
    property Item gap
    property real offset
    property string label
    property bool open
    property real reserved
    property int length: 200
    property string phase
    property real next: -1

    function openAt(cut) {
        if (open && Math.abs(cut - split.cut) < 1)
            return
        if (split.gap > 0) {
            next = cut
            if (open)
                shut(cut > split.cut)
            return
        }
        begin(cut)
    }

    function begin(cut) {
        console.log("PROTO begin open " + label)
        next = -1
        split.cut = cut
        split.prepared = true
        gap.wanted = true
        reserved = gap.fullHeight
        open = true
        var bottom = offset + cut + gap.fullHeight + Theme.paddingLarge
        run("open", gap.fullHeight, Math.max(flick.contentY, bottom - flick.height))
    }

    function close() {
        next = -1
        if (open)
            shut(false)
    }

    function shut(keepBelow) {
        open = false
        console.log("PROTO begin close " + label)
        var hidden = Math.max(0, Math.min(split.gap, flick.contentY - offset - split.cut))
        var last = Math.max(0, offset + split.fullHeight - flick.height)
        var target = flick.contentY - (keepBelow ? split.gap : hidden)
        run("close", 0, Math.max(0, Math.min(last, target)))
    }

    function run(name, gapTo, contentTo) {
        animation.stop()
        phase = name
        gapAnimation.to = gapTo
        contentAnimation.to = contentTo
        animation.start()
    }

    ParallelAnimation {
        id: animation

        onStarted: console.log("PROTO start " + motion.phase + " " + motion.label)
        onStopped: {
            console.log("PROTO end " + motion.phase + " " + motion.label)
            if (motion.open || motion.split.gap > 0)
                return
            motion.reserved = 0
            motion.gap.wanted = false
            if (motion.next >= 0)
                motion.begin(motion.next)
        }

        NumberAnimation {
            id: gapAnimation

            target: motion.split
            property: "gap"
            duration: motion.length
            easing.type: Easing.InOutQuad
        }
        NumberAnimation {
            id: contentAnimation

            target: motion.flick
            property: "contentY"
            duration: motion.length
            easing.type: Easing.InOutQuad
        }
    }
}
