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
        return part(name).visible ? Find.named(part(name), "currentHit").list.length : 0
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
        Find.same(["marksInColumns", "marksInCorner"].map(strong).join(), "1,1", "strong marks in the frozen parts")
        Find.same(part("marksInColumns").y, panes.rowsSolid, "top of the marks beside the frozen row")
        down = grid.contentY
        grid.contentX = 1
        field.text = "head 12"
    }

    function inFrozenRow() {
        var area = finder.hit.areas[0]
        var left = area.x * body.zoom - grid.contentX
        Find.same(grid.contentY, down, "way down for a hit in the frozen row")
        Find.same(left >= panes.columnsKept && left + area.width * body.zoom <= grid.width, true, "hit beside the frozen column")
        Find.same(strong("marksInRows"), 1, "strong mark in the frozen row")
    }

    function upAgain() {
        field.text = "row 10"
    }

    function belowFrozenRow() {
        var top = finder.hit.areas[0].y * body.zoom - grid.contentY
        Find.same(grid.contentY < down && top >= panes.rowsKept, true, "hit found upwards is not under the frozen row")
    }
}
