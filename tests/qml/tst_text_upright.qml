// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    property real placeBefore

    steps: [
        { until: opened, check: turnWidthFirst },
        { until: laidOutAgain, check: turnBackWidthFirst },
        { until: laidOutAgain, check: turnHeightFirst },
        { until: laidOutAgain, check: turnBackHeightFirst },
        { until: laidOutAgain, check: enlarge },
        { until: laidOutAgain, check: turnWidthFirst },
        { until: laidOutAgain, check: turnBackWidthFirst },
        { until: laidOutAgain, check: readOnSideways },
        { until: laidOutAgain, check: scrollAndTurnBack },
        { until: laidOutAgain, check: scrolledLineIsOnTop }
    ]

    function markTop() {
        placeBefore = flick.contentY
        file.mark(8, 0, body.width / body.zoom / 2, body.position().y)
    }

    function topIsKept(when) {
        Find.same(Math.abs(file.marked(8).y - body.position().y) * body.zoom < 2, true, "line at the top " + when)
    }

    function nearTheEnd() {
        flick.contentY = Math.round((flick.contentHeight - flick.height) * 0.95)
        markTop()
    }

    function turnWidthFirst() {
        nearTheEnd()
        page.width = 910
        page.height = 540
    }

    function turnBackWidthFirst() {
        topIsKept("on its side")
        page.width = 540
        page.height = 960
    }

    function turnHeightFirst() {
        Find.same(flick.contentY, placeBefore, "place upright again")
        page.height = 540
        page.width = 910
    }

    function turnBackHeightFirst() {
        topIsKept("on its side once more")
        page.height = 960
        page.width = 540
    }

    function enlarge() {
        Find.same(flick.contentY, placeBefore, "place upright once more")
        page.textZoom = 5
    }

    function readOnSideways() {
        Find.same(flick.contentY, placeBefore, "place in the largest text upright again")
        page.width = 910
        page.height = 540
    }

    function scrollAndTurnBack() {
        flick.contentY = Math.floor(flick.contentHeight - flick.height) - 900
        markTop()
        page.height = 960
        page.width = 540
    }

    function scrolledLineIsOnTop() {
        topIsKept("after scrolling on its side")
    }
}
