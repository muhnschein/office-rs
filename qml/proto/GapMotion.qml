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

    function openAt(cut) {
        console.log("PROTO begin open " + label)
        animation.stop()
        split.gap = 0
        split.cut = cut
        split.prepared = true
        gap.wanted = true
        reserved = gap.fullHeight
        open = true
        var bottom = offset + cut + gap.fullHeight + Theme.paddingLarge
        run("open", gap.fullHeight, Math.max(flick.contentY, bottom - flick.height))
    }

    function close() {
        if (!open)
            return
        open = false
        console.log("PROTO begin close " + label)
        var hidden = Math.max(0, Math.min(split.gap, flick.contentY - offset - split.cut))
        var last = Math.max(0, offset + split.fullHeight - flick.height)
        run("close", 0, Math.min(last, flick.contentY - hidden))
    }

    function run(name, gapTo, contentTo) {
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
            if (!motion.open) {
                motion.reserved = 0
                motion.gap.wanted = false
            }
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
