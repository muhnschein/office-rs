// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    property real placeBefore
    property real zoomBefore

    steps: [
        { until: opened, check: turnAfterPinch },
        { until: opened, check: turnBack },
        { until: backAtPlace, check: enlarge },
        { until: laidOutAgain, check: turnWithoutNewLayout },
        { until: lineIsOnTop, check: turnLargeBack },
        { until: backAtPlace, check: end }
    ]

    function turn(wide) {
        page.width = wide ? 910 : 540
        page.height = wide ? 540 : 960
    }

    function backAtPlace() {
        return laidOutAgain() && flick.contentY === placeBefore
    }

    function lineIsOnTop() {
        return laidOutAgain() && Math.abs(file.marked(8).y - body.position().y) * body.zoom < 3
    }

    function nearTheEnd() {
        flick.contentY = Math.round((flick.contentHeight - flick.height) * 0.9)
        placeBefore = flick.contentY
    }

    function turnAfterPinch() {
        Find.named(body, "pinch").hold(10, 10)
        nearTheEnd()
        turn(true)
    }

    function enlarge() {
        page.textZoom = 50
    }

    function turnWithoutNewLayout() {
        nearTheEnd()
        file.mark(8, 0, body.width / body.zoom / 2, body.position().y)
        zoomBefore = body.zoom
        turn(true)
    }

    function turnBack() {
        turn(false)
    }

    function turnLargeBack() {
        Find.same(body.zoom > zoomBefore * 1.5, true, "larger letters on its side")
        turn(false)
    }

    function end() {
        Find.same(body.zoom, zoomBefore, "letters upright again")
    }
}
