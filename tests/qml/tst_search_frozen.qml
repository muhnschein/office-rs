// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    property Item bar
    property Item field
    property Item grid
    property Item panes
    property QtObject finder
    property real aside
    property real down

    fileName: "frozen.xlsx"
    steps: [
        { until: shown, check: openSearch },
        { until: found, check: inFrozenColumn },
        { until: covered, check: marksInColumn },
        { until: covered, check: markCutOff },
        { until: found, check: inFrozenRow },
        { until: covered, check: upAgain },
        { until: found, check: belowFrozenRow }
    ]

    function found() {
        return finder.active && !finder.searching
    }

    function covered() {
        var names = ["frozenRows", "frozenColumns", "frozenCorner"]
        names.forEach(function(name) {
            var pane = part(name)
            if (pane.item && !pane.item.resting)
                pane.item.filled = true
        })
        return panes.rowsSolid > 0 && panes.columnsSolid > 0
    }

    function part(name) {
        return Find.named(body, name)
    }

    function strong(name) {
        var mark = markIn(name)
        return !!mark && part(name).visible && mark.visible
    }

    function markIn(name) {
        return Find.named(part(name), "currentHit").itemAt(0)
    }

    function openSearch() {
        bar = Find.named(page, "searchBar")
        field = Find.named(page, "searchField")
        grid = part("grid")
        panes = part("panes")
        finder = bar.finder
        Find.named(page, "search").clicked()
        aside = grid.contentWidth - grid.width
        grid.contentX = aside
        field.text = "row 50"
    }

    function inFrozenColumn() {
        Find.same(bar.count, "1 of 1", "hits in the frozen column")
        Find.same(grid.contentX, aside, "way across for a hit in the frozen column")
        Find.same(grid.contentY > 0, true, "scrolled down to the hit")
    }

    function marksInColumn() {
        var area = finder.hit.areas[0]
        var top = area.y * body.zoom - grid.contentY
        Find.same(top >= panes.rowsTaken && top + area.height * body.zoom <= grid.height, true, "hit between the frozen row and the bar")
        Find.same(["marksOnSheet", "marksInRows", "marksInColumns", "marksInCorner"].map(strong).join(), "false,false,true,false",
                  "parts with the strong mark")
        var mark = markIn("marksInColumns")
        Find.same(Math.abs(mark.mapToItem(grid, 0, 0).y - top) < 0.01, true, "top of the strong mark")
        Find.same(Math.abs(mark.height - area.height * body.zoom) < 0.01, true, "height of the strong mark")
        Find.same(Math.abs(mark.source.sourceRect.y - (top - panes.rowsSolid)) < 0.01, true, "what is drawn in the strong mark")
        Find.same(part("marksInColumns").y, panes.rowsSolid, "top of the marks beside the frozen row")
        grid.contentY = area.y * body.zoom - panes.rowsSolid + 10
    }

    function markCutOff() {
        var mark = markIn("marksInColumns")
        Find.same(Math.abs(mark.height - (finder.hit.areas[0].height * body.zoom - 10)) < 1, true, "strong mark half under the frozen row")
        Find.same(mark.source.sourceRect.y, 0, "strong mark draws only what is in sight")
        down = grid.contentY
        grid.contentX = 1
        field.text = "head 12"
    }

    function inFrozenRow() {
        var area = finder.hit.areas[0]
        var left = area.x * body.zoom - grid.contentX
        Find.same(grid.contentY, down, "way down for a hit in the frozen row")
        Find.same(left >= panes.columnsKept && left + area.width * body.zoom <= grid.width, true, "hit beside the frozen column")
        Find.same(strong("marksInRows"), true, "strong mark in the frozen row")
    }

    function upAgain() {
        field.text = "row 10"
    }

    function belowFrozenRow() {
        var top = finder.hit.areas[0].y * body.zoom - grid.contentY
        Find.same(grid.contentY < down && top >= panes.rowsKept, true, "hit found upwards is not under the frozen row")
    }
}
