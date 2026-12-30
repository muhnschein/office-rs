// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    property real placeBefore
    property real gapBefore

    steps: [
        { until: opened, check: turnThere },
        { until: laidOutAgain, check: turnHere },
        { until: laidOutAgain, check: openLowNote },
        { until: gapOpen, check: turnWithNoteLow },
        { until: laidOutAgain, check: noteComesIntoSight },
        { until: laidOutAgain, check: turnWithNotePartlyAbove },
        { until: laidOutAgain, check: turnHere },
        { until: laidOutAgain, check: turnFarBelowNote },
        { until: laidOutAgain, check: farPlaceIsKept },
        { until: laidOutAgain, check: noteGrowsOutOfSight }
    ]

    function turn(wide) {
        page.width = wide ? 910 : 540
        page.height = wide ? 400 : 960
    }

    function turnThere() {
        flick.contentY = Math.round(spots.note2.y * body.zoom) - 500
        placeBefore = flick.contentY
        turn(true)
    }

    function turnHere() {
        turn(false)
    }

    function openLowNote() {
        Find.same(flick.contentY, placeBefore, "place without a note")
        tap("note2")
    }

    function turnWithNoteLow() {
        Find.same(flick.contentY, placeBefore, "place with a note that opened in sight")
        gapBefore = motion.at
        turn(true)
    }

    function noteComesIntoSight() {
        Find.same(motion.at > flick.contentY && motion.at < flick.contentY + flick.height, true, "note in sight on its side")
        turn(false)
    }

    function turnWithNotePartlyAbove() {
        Find.same(flick.contentY, placeBefore, "place above a note upright again")
        Find.same(Math.abs(motion.at - gapBefore) < 1, true, "gap below its line upright again")
        flick.contentY = Math.round(motion.at) + 40
        placeBefore = flick.contentY
        turn(true)
    }

    function turnFarBelowNote() {
        Find.same(flick.contentY, placeBefore, "place inside a note upright again")
        flick.contentY = Math.round(motion.at + motion.size) + 700
        placeBefore = flick.contentY
        file.mark(8, 0, body.width / body.zoom / 2, body.position().y)
        turn(true)
    }

    function farPlaceIsKept() {
        Find.same(Math.abs(file.marked(8).y - body.position().y) * body.zoom < 2, true, "line at the top with a note far above")
        Find.same(motion.size, motion.fullSize, "height of the gap far above")
        motion.fullSize += 40
        placeBefore += 40
        turn(false)
    }

    function noteGrowsOutOfSight() {
        Find.same(flick.contentY, placeBefore, "place below a note upright again")
        motion.fullSize += 40
        Find.same(flick.contentY, placeBefore + 40, "place below a note that grew")
        flick.contentY = Math.floor(flick.contentHeight - flick.height)
        placeBefore = flick.contentY
        motion.fullSize -= 40
        Find.same(flick.contentY, placeBefore - 40, "place at the end below a note that shrank")
        flick.contentY = 0
        page.height = 260
        motion.fullSize -= 40
        Find.same(motion.size + " " + flick.contentY, motion.fullSize + " 0", "place above a note that shrank")
        page.height = 960
    }
}
