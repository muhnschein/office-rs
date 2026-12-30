// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    steps: [
        { until: opened, check: openNoteAgain },
        { until: gapOpen, check: narrowThePage },
        { until: laidOutAgain, check: gapFollowsNarrowPage },
        { until: laidOutAgain, check: openNoteAgain },
        { until: gapOpen, check: readOnAndNarrow },
        { until: laidOutAgain, check: placeKeptFarFromNote },
        { until: laidOutAgain, check: openNoteAgain },
        { until: gapOpen, check: lowThePage },
        { until: gapOpen, check: lineStaysAboveTallNote }
    ]

    function narrowThePage() {
        page.width = 300
    }

    function gapFollowsNarrowPage() {
        Find.same(motion.open, true, "gap after the page became narrower")
        Find.same(motion.size, motion.fullSize, "height of the gap after the page became narrower")
        Find.same(Math.abs(motion.at - body.gapPlace()) < 1, true, "gap below the note's line on the narrower page")
        body.forgetAtOnce()
        page.width = 540
    }

    function readOnAndNarrow() {
        flick.contentY = motion.at + motion.size + 900
        file.mark(8, 0, 20, body.position().y)
        page.width = 400
    }

    function placeKeptFarFromNote() {
        Find.same(motion.open, true, "gap far above after the page became narrower")
        Find.same(Math.abs(motion.at - body.gapPlace()) < 1, true, "gap far above below its line")
        Find.same(Math.abs(file.marked(8).y - body.position().y) * body.zoom < Theme.itemSizeSmall, true, "text at the top after the page became narrower")
        body.forgetAtOnce()
        page.width = 540
    }

    function lowThePage() {
        page.width = 540
        body.forgetAtOnce()
        page.height = 260
        flick.contentY = 0
        tap("note1")
    }

    function lineStaysAboveTallNote() {
        var top = body.taleAreas[0].y * body.zoom - flick.contentY
        Find.same(motion.fullSize > flick.height, true, "note taller than the page")
        Find.same(top >= 0 && motion.at - flick.contentY <= flick.height, true, "line of a note taller than the page")
        page.height = 960
    }
}
