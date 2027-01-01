// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    id: root

    property Item bar
    property Item field
    property QtObject finder
    property real firstTop
    property int all
    property var belowTheNote

    steps: [
        { until: opened, check: openSearch },
        { until: found, check: manyHits },
        { until: found, check: firstHit },
        { until: found, check: nextHit },
        { until: found, check: beforeTheFirst },
        { until: found, check: nothingFound },
        { until: found, check: hitInNote },
        { until: gapOpen, check: noteOpened },
        { until: atFirstOfMany, check: goBelowTheNote },
        { until: gapOpen, check: noteShutAgain },
        { until: found, check: goesOnFromTheHeading },
        { until: found, check: startsWhereTheWordWas },
        { until: found, check: closeFarFromTheHit },
        { until: wordHeld, check: liftFinger },
        { until: gapOpen, check: openMore },
        { until: moreShown, check: searchHeldWord },
        { until: found, check: heldWordIsTheFirstHit },
        { until: found, check: writingEndsTheSearch },
        { until: writing, check: searchShut },
        { until: found, check: writeAgain },
        { until: writing, check: openToolsAtCaret },
        { until: gapOpen, check: searchWithToolsOpen },
        { until: atFirstOfMany, check: noteKeepsTheSearch },
        { until: gapShut, check: holdAnyWord },
        { until: wordHeld, check: liftFinger },
        { until: gapOpen, check: cutWord },
        { until: undoShown, check: undoGivesWay }
    ]

    function found() {
        return finder.active && !finder.searching
    }

    function named(name) {
        return Find.named(page, name)
    }

    function hitInSight() {
        var area = finder.hit.areas[0]
        var top = motion.toView(area.y * body.zoom) - flick.contentY
        return top >= 0 && top + area.height * body.zoom <= flick.height
    }

    function marksOn(area) {
        var y = motion.toView(area.y * body.zoom)
        var light = Find.named(body, "otherHits").places().filter(function(mark) {
            return Math.abs(mark.x - area.x * body.zoom) < 0.01 && Math.abs(mark.y - y) < 0.01
        })
        var solid = Find.named(body, "currentHit").list.filter(function(mark) { return mark.x === area.x && mark.y === area.y })
        return light.length + " " + solid.length
    }

    function openSearch() {
        bar = named("searchBar")
        field = named("searchField")
        finder = bar.finder
        Find.same([bar.visible, bar.height].join(), "false,0", "search bar before a search")
        named("search").clicked()
        Find.same([bar.visible, bar.typing].join(), "true,true", "search bar once asked for")
        Find.same(flick.height, page.height - bar.height - Find.named(body, "header").height, "room left for the text")
        Find.same(field.focus, true, "focus of the field")
        Find.same(named("closeEmptySearch").icon.source.toString(), "image://theme/icon-m-cancel", "sign beside an empty field")
        field.text = "e"
        Find.same(named("clearSearch").icon.source.toString(), "image://theme/icon-m-clear", "sign beside a word")
    }

    function manyHits() {
        Find.same(Find.named(body, "otherHits").visible, true, "light marks shown")
        Find.same(Find.named(body, "otherHits").places().length > 0, true, "light marks")
        field.text = "crossbeams"
    }

    function firstHit() {
        all = finder.count
        Find.same(bar.count, "1 of " + all, "count under the word")
        Find.same(hitInSight(), true, "first hit in sight")
        Find.same(Find.named(body, "currentHit").list.length, 1, "strong marks")
        firstTop = finder.hit.areas[0].y
        for (var i = 1; i < all; ++i) {
            var last = finder.hit.areas[0]
            named("nextHit").clicked(null)
            Find.same(finder.at, i + 1, "place after a step")
            Find.same(hitInSight(), true, "hit " + (i + 1) + " in sight")
            Find.same(marksOn(finder.hit.areas[0]), "0 1", "light and strong marks on hit " + (i + 1))
            Find.same(marksOn(last), "1 0", "light and strong marks on hit " + i)
            Find.same(Find.named(body, "otherHits").changes, finder.changes, "changes the light marks know")
        }
        Find.same(flick.contentY > 0, true, "text scrolled to the last hit")
        named("nextHit").clicked(null)
    }

    function nextHit() {
        Find.same([finder.at, finder.hit.areas[0].y === firstTop, hitInSight()].join(), "1,true,true", "hit after the last")
        named("previousHit").clicked(null)
    }

    function beforeTheFirst() {
        Find.same([finder.at, hitInSight()].join(), all + ",true", "hit before the first")
        named("whole").checked = true
        field.text = "crossbeam"
    }

    function nothingFound() {
        Find.same(bar.count, "No matches", "count of nothing")
        Find.same([named("nextHit").enabled, named("previousHit").enabled, named("closeSearch").enabled].join(),
                  "false,false,true", "buttons without a hit")
        Find.same(named("searchWhere").text, "Whole words only", "why nothing is found")
        Find.same(Find.named(body, "currentHit").list.length, 0, "strong marks without a hit")
        named("whole").checked = false
        field.text = "metre"
    }

    function hitInNote() {
        Find.same([finder.count, finder.hit.inNote].join(), "1,true", "hit in a note")
        Find.same(body.tale.label, "1", "note opened by a hit")
    }

    function noteOpened() {
        var text = Find.named(body, "noteText").text
        Find.same(text.indexOf("<span class=\"here\">metre</span>") > 0, true, "marked word in the note")
        Find.same(hitInSight(), true, "sign of the note in sight")
        Find.same(Find.named(body, "motion").inSight(), true, "note found by search in sight")
        Find.same(Find.named(body, "currentHit").list.length, 0, "strong marks on the sign of the note")
        flick.movementStarted()
        flick.contentY = 0
        body.bringFound()
        Find.same(flick.contentY, 0, "place scrolled to by hand beside an open note")
        field.text = "virtanen"
    }

    function atFirstOfMany() {
        return found() && finder.count >= 3
    }

    function goBelowTheNote() {
        while (!finder.hit.inNote) {
            belowTheNote = finder.hit.areas[0]
            finder.step(1)
        }
    }

    function noteShutAgain() {
        Find.same(motion.at > 0 && motion.toView(belowTheNote.y * body.zoom) > belowTheNote.y * body.zoom, true,
                  "match moved down by the note")
        Find.same(marksOn(belowTheNote), "1 0", "light and strong marks below the note")
        Find.same(Find.named(body, "otherHits").gapAt, motion.at, "start of the gap the light marks know")
        Find.same(!!body.tale, true, "note opened on the way")
        finder.step(1)
        Find.same([finder.hit.inNote, finder.hit.paragraph].join(), "true,1", "second hit in the same note")
        Find.same(body.shownTale === body.tale, true, "note stays for its next hit")
        finder.step(1)
        Find.same([body.tale, motion.open, motion.size].join(), ",false,0", "note once the search went on")
        field.text = "crossbeams"
    }

    function goesOnFromTheHeading() {
        headerGivesWay(flick)
        finder.step(-finder.at)
        var lowest = finder.hit.areas[0].y
        finder.step(1)
        var above = body.titles().filter(function(title) { return title.y < lowest })
        var heading = above[above.length - 1]
        body.goToTitle(above.length - 1)
        var top = flick.contentY
        flick.anchors.bottomMargin = 40
        Find.same(flick.contentY, top, "heading picked once the room changes")
        flick.anchors.bottomMargin = 0
        finder.step(1)
        Find.same([finder.at > 2, finder.hit.areas[0].y >= heading.y].join(), "true,true", "next match below the heading picked")
    }

    function startsWhereTheWordWas() {
        while (finder.at < all)
            finder.step(1)
        flick.contentY = 0
        flick.anchors.bottomMargin = 40
        Find.same(hitInSight(), true, "hit in sight once the room changes")
        flick.movementStarted()
        flick.contentY = 0
        flick.anchors.bottomMargin = 0
        Find.same(flick.contentY, 0, "place scrolled to by hand once the room changes")
        named("searchWord").clicked(null)
        Find.same(field.focus, true, "focus after a tap on the word")
        field.text = "crossbeam"
        Find.same(finder.searching, true, "searching for the changed word")
    }

    function closeFarFromTheHit() {
        Find.same(finder.at, all, "place after the word was changed")
        var area = finder.hit.areas[0]
        flick.contentY = 0
        bar.close()
        Find.same([bar.visible, finder.active, finder.count].join(), "false,false,0", "search once closed")
        Find.same(Find.named(body, "otherHits").finder, 0, "work left for the light marks")
        Find.same(flick.contentY, 0, "place of the text after closing the search")
        body.hold((area.x + area.width / 2) * body.zoom, (area.y + area.height / 2) * body.zoom)
    }

    function wordHeld() {
        return body.selecting
    }

    function liftFinger() {
        body.letGo()
    }

    function openMore() {
        Find.named(body, "more").clicked(null)
    }

    function moreShown() {
        return !!Find.named(pageStack.currentPage, "searchHeld") && !pageStack.busy
    }

    function searchHeldWord() {
        Find.named(pageStack.currentPage, "searchHeld").clicked(null)
        Find.same([field.text, bar.typing, body.occupied].join(), "crossbeams,false,true", "word held in the text")
    }

    function heldWordIsTheFirstHit() {
        if (body.selecting)
            return false
        Find.same([finder.at, bar.visible, motion.open].join(), all + ",true,false", "search for the held word")
        bar.close()
        body.searchAsked("larch\nsecond")
        Find.same(field.text, "larch", "first line of the words held")
        bar.close()
        body.searchAsked("larch")
        Find.same(finder.active, true, "search for the same word again")
        return true
    }

    function writingEndsTheSearch() {
        Find.same(finder.count > 0, true, "held words are found")
        body.write({ x: 60, y: 60 })
    }

    function searchShut() {
        Find.same([bar.visible, finder.active].join(), "false,false", "search once writing begins")
        named("search").clicked()
        Find.same([body.writing, field.text, finder.active].join(), "false,larch,false", "search asked for while writing")
        field.focus = false
        bar.typingChanged()
    }

    function writeAgain() {
        body.write({ x: 60, y: 60 })
    }

    function openToolsAtCaret() {
        Find.named(body, "caretHandle").tapped()
    }

    function searchWithToolsOpen() {
        Find.same([body.caretTools, body.occupied].join(), "true,true", "tools open at the caret")
        named("search").clicked()
        Find.same([body.caretTools, motion.open, bar.visible].join(), "false,false,true", "search asked for over open tools")
        field.text = "virtanen"
    }

    function noteKeepsTheSearch() {
        while (!finder.hit.inNote)
            finder.step(1)
        Find.same(!!body.tale, true, "note opened by the search")
        while (finder.hit.inNote)
            finder.step(1)
        Find.same([bar.visible, finder.active, motion.open].join(), "true,true,false", "search once its note shut")
        bar.close()
        Find.same([file.unsaved, file.drafting].join(), "false,false", "changes after searching")
    }

    function holdAnyWord() {
        flick.contentY = 0
        body.hold(100, 60)
    }

    function cutWord() {
        Find.named(body, "cut").clicked(null)
    }

    function undoShown() {
        return file.canUndo && gapShut()
    }

    function undoGivesWay() {
        named("search").clicked()
        headerGivesWay(flick)
        Find.same(Find.named(body, "strip").visible, true, "undo once there is room again")
    }
}
