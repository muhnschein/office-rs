// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    property Item bar
    property Item field
    property Item grid
    property QtObject finder

    fileName: "budget.xlsx"
    steps: [
        { until: shown, check: openSearch },
        { until: found, check: firstCell },
        { until: found, check: wholeCell },
        { until: found, check: otherSheet },
        { until: found, check: typingEndsTheSearch },
        { until: answered, check: lentValueStays }
    ]

    function found() {
        return finder.active && !finder.searching
    }

    function named(name) {
        return Find.named(page, name)
    }

    function hitInSight() {
        var area = finder.hit.areas[0]
        var x = area.x * body.zoom - grid.contentX
        var y = area.y * body.zoom - grid.contentY
        return x >= 0 && y >= 0 && x + area.width * body.zoom <= grid.width && y + area.height * body.zoom <= grid.height
    }

    function openSearch() {
        bar = named("searchBar")
        field = named("searchField")
        grid = Find.named(body, "grid")
        finder = bar.finder
        named("search").clicked()
        Find.same(named("whole").text, "Whole cell", "switch for whole cells")
        field.text = "a"
    }

    function firstCell() {
        Find.same([finder.at, finder.hit.page, hitInSight()].join(), "1,0,true", "first cell")
        Find.same(finder.count > 2, true, "several cells")
        headerGivesWay(grid)
        Find.same(named("head").visible, true, "list of sheets once there is room again")
        page.height = bar.height + Find.named(body, "header").fullHeight + 3 * Theme.itemSizeExtraSmall + Find.named(body, "letters").height
        Find.same([body.headRoom, named("head").visible].join(), "0,false", "list of sheets without room for it")
        page.height = 960
        Find.same(body.headRoom > 0, true, "header and list of sheets once there is room again")
        for (var i = 1; finder.at < finder.count - 1; ++i) {
            finder.step(1)
            Find.same([finder.at, body.page, hitInSight()].join(), (i + 1) + ",0,true", "next cell")
        }
        Find.same(named("searchWhere").text, file.pageName(0), "sheet of the hit")
        Find.same(Find.named(body, "currentHit").list.length, 1, "strong mark")
        field.text = "food"
        named("whole").checked = true
    }

    function wholeCell() {
        Find.same(bar.count, "1 of 1", "whole cells")
        named("whole").checked = false
        field.text = "square"
    }

    function otherSheet() {
        Find.same([finder.count, finder.hit.page, body.page, hitInSight()].join(), "1,1,1,true", "hit in another sheet")
        Find.same(named("searchWhere").text, file.pageName(1), "name of the other sheet")
    }

    function typingEndsTheSearch() {
        body.show(0)
        grid.anchors.bottomMargin = 40
        Find.same(body.page, 0, "sheet picked by hand once its room changes")
        grid.anchors.bottomMargin = 0
        body.type("A2")
        Find.same([body.page, body.mode, body.cell].join(), "0,typing,A2", "cell tapped while the hit is on another sheet")
        Find.same([bar.visible, finder.active].join(), "false,false", "search once a cell is written in")
        named("search").clicked()
        Find.same([body.mode, bar.visible].join(), ",true", "search asked for while typing")
        bar.close()
        body.type("A2")
        Find.named(body, "field").put("=SUM(", 5)
        named("search").clicked()
        Find.same([body.mode, bar.visible].join(), "typing,false", "search with a mistake in a cell")
        Find.named(body, "field").put("77", 2)
        page.goAway()
        Find.same(body.lent > 0, true, "value lent while the app is in the background")
        named("search").clicked()
        Find.same([body.mode, body.lent, bar.visible].join(), ",0,true", "search asked for once the app is back")
        body.cancel()
    }

    function answered() {
        return !file.working && !page.drafting && !body.blocked
    }

    function lentValueStays() {
        Find.same(body.inputOf("A2"), "77", "lent value once search was opened")
    }
}
