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
        { until: laidOutAgain, check: openNoteAgain },
        { until: gapOpen, check: tallNoteTurned },
        { until: laidOutAgain, check: lineOfNoteIsShown },
        { until: laidOutAgain, check: readFarBelowNote },
        { until: laidOutAgain, check: turnBack },
        { until: laidOutAgain, check: turnOnceMore },
        { until: laidOutAgain, check: turnBack },
        { until: laidOutAgain, check: readWithNoteInSight },
        { until: laidOutAgain, check: noteStaysInSight },
        { until: laidOutAgain, check: placeWithNoteIsBack }
    ]

    function turn(wide) {
        page.width = wide ? 910 : 540
        page.height = wide ? 540 : 960
    }

    function turnThere() {
        flick.contentY = 300
        turn(true)
    }

    function turnHere() {
        turn(false)
    }

    function tallNoteTurned() {
        placeBefore = flick.contentY
        turn(true)
    }

    function lineOfNoteIsShown() {
        Find.same(Math.abs(motion.at - motion.inset - flick.contentY) < 1, true, "line of a note opened between two turns")
        turn(false)
    }

    function readFarBelowNote() {
        Find.same(flick.contentY, placeBefore, "place with a note opened between two turns")
        flick.contentY = motion.at + motion.size + 1500
        placeBefore = flick.contentY
        file.mark(8, 0, body.width / body.zoom / 2, body.position().y)
        turn(true)
    }

    function turnBack() {
        Find.same(Math.abs(file.marked(8).y - body.position().y) * body.zoom < 2, true, "line at the top with a note far above")
        Find.same(motion.size, motion.fullSize, "height of the gap far above")
        turn(false)
    }

    function turnOnceMore() {
        Find.same(flick.contentY, placeBefore, "place upright again below a note")
        turn(true)
    }

    function readWithNoteInSight() {
        Find.same(flick.contentY, placeBefore, "place upright once more below a note")
        motion.fullSize += 40
        Find.same(flick.contentY, placeBefore + 40, "place below a note that grew")
        flick.contentY = 0
        page.height = 260
        motion.fullSize -= 40
        Find.same(motion.size + " " + flick.contentY, motion.fullSize + " 0", "place above a note that shrank")
        page.height = 960
        flick.contentY = Math.round(motion.at) - 300
        placeBefore = flick.contentY
        gapBefore = motion.at
        turn(true)
    }

    function noteStaysInSight() {
        Find.same(motion.fullSize > flick.height, true, "note taller than the page on its side")
        Find.same(Math.abs(motion.at - motion.inset - flick.contentY) < 1, true, "note's line at the top on its side")
        turn(false)
    }

    function placeWithNoteIsBack() {
        Find.same(Math.abs(motion.at - gapBefore) < 1, true, "gap below its line upright again")
        Find.same(flick.contentY, placeBefore, "place with a note in sight upright again")
    }
}
