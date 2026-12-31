// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    property real placeBefore

    steps: [
        { until: opened, check: turnHere },
        { until: laidOutAgain, check: openLowNote },
        { until: gapOpen, check: turnThere },
        { until: noteFits, check: noteShrinks },
        { until: noteFits, check: turnHere },
        { until: noteFits, check: placeIsKept },
        { until: noteFits, check: noteShrinks },
        { until: noteFits, check: turnHere },
        { until: noteFits, check: placeIsStillKept }
    ]

    function noteFits() {
        return laidOutAgain() && gapOpen()
    }

    function turn(wide) {
        page.width = wide ? 960 : 480
        page.height = wide ? 420 : 854
    }

    function openLowNote() {
        findSpots()
        flick.contentY = Math.max(0, Math.round(spots.note1.y * body.zoom) - 600)
        tap("note1")
    }

    function turnThere() {
        placeBefore = flick.contentY
        turn(true)
    }

    function turnHere() {
        turn(false)
    }

    function placeIsKept() {
        Find.same(flick.contentY, placeBefore, "place above a low note upright again")
        turn(true)
    }

    function noteShrinks() {
        motion.fullSize -= 40
    }

    function placeIsStillKept() {
        Find.same(flick.contentY, placeBefore, "place above a low note that shrank on its side")
    }
}
