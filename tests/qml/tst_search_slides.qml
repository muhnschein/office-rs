// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    property Item bar
    property Item field
    property QtObject finder

    fileName: "notes.pptx"
    steps: [
        { until: shown, check: openSearch },
        { until: found, check: onSlide },
        { until: gapOpen, check: inNotes },
        { until: longNotesOpen, check: aboveLongNotes },
        { until: gapShut, check: lastSlide },
        { until: found, check: noteEndsWithTheSearch },
        { until: gapOpen, check: closeSearch },
        { until: gapShut, check: openNotesAgain },
        { until: gapOpen, check: findNothing },
        { until: nothing, check: notesGone },
        { until: found, check: holdSlide },
        { until: held, check: moveSlide },
        { until: undoShown, check: searchShut },
        { until: letGo, check: stillSearching },
        { until: undoShown, check: undoGivesWay }
    ]

    function found() {
        return finder.active && !finder.searching && finder.count > 0
    }

    function held() {
        return body.held === 1 && gapOpen()
    }

    function named(name) {
        return Find.named(page, name)
    }

    function lightMarksOn(item, slide) {
        if (item.objectName === "otherHits")
            return item.page === slide ? item.places().length : 0
        return Array.prototype.reduce.call(item.children, function(sum, child) { return sum + lightMarksOn(child, slide) }, 0)
    }

    function hitInSight() {
        var area = finder.hit.areas[0]
        var y = body.top(finder.hit.page) + area.y * body.zoom - flick.contentY
        return y >= 0 && y + area.height * body.zoom <= flick.height
    }

    function openSearch() {
        bar = named("searchBar")
        field = named("searchField")
        finder = bar.finder
        named("search").clicked()
        field.text = "april"
    }

    function onSlide() {
        Find.same([bar.count, named("searchWhere").text, hitInSight()].join(), "1 of 3,Slide 2,true", "hit on a slide")
        Find.same(named("searchWhere").parent.columns, 1, "count and place in a narrow bar")
        bar.width = 3 * page.width
        Find.same([named("searchWhere").text, named("searchWhere").parent.columns].join(), " \u00b7 Slide 2,2", "place in a wide bar")
        bar.width = page.width
        Find.same(motion.open, false, "gap for a hit on a slide")
        headerGivesWay(flick)
        Find.same([lightMarksOn(body, 1), lightMarksOn(body, 4)].join(), "0,1", "light marks on both slides")
        finder.step(1)
        Find.same(named("searchWhere").text, "Slide 2, in the notes", "hit in the notes")
        Find.same(body.noted, 1, "slide with its notes open")
    }

    function inNotes() {
        Find.same(motion.at, 2 * body.step, "place of the notes")
        Find.same(motion.size, Find.named(body, "foundNotes").height, "height of the notes")
        Find.same(Find.named(body, "gap").visible, false, "tools while notes are shown")
        var texts = Find.named(body, "foundNotes")
        Find.same(texts.paragraphs.length > 3 && texts.paragraphs.join().indexOf("<span class=\"here\">April</span>") > 0, true,
                  "marked word in the notes")
        var line = motion.at + texts.placeOf(finder.hit.paragraph, finder.hit.share) - flick.contentY
        Find.same(line >= 0 && line < flick.height, true, "marked word in sight")
        flick.contentY += line
        body.bringNote()
        line = motion.at + texts.placeOf(finder.hit.paragraph, finder.hit.share) - flick.contentY
        Find.same(line >= Theme.itemSizeExtraSmall, true, "whole line of the marked word below the edge")
        flick.movementStarted()
        flick.contentY = 0
        body.bringNote()
        Find.same(flick.contentY, 0, "place scrolled to by hand beside open notes")
        texts.height = body.room - body.step + Theme.paddingLarge
    }

    function longNotesOpen() {
        return gapOpen() && !body.toolsFit
    }

    function aboveLongNotes() {
        Find.same(body.coveredAt(motion.at - 1), false, "slide above long notes can be tapped")
        finder.step(1)
        Find.same(body.noted, -1, "notes once the search went on")
    }

    function lastSlide() {
        Find.same([finder.hit.page, hitInSight()].join(), "4,true", "hit on the last slide")
        field.text = "larch"
    }

    function noteEndsWithTheSearch() {
        Find.same(finder.hit.inNote, true, "hit in notes only")
    }

    function closeSearch() {
        var before = flick.contentY
        body.revealHeld()
        Find.same([before > 0, flick.contentY].join(), "true," + before, "place once the phone was turned beside open notes")
        named("closeSearch").clicked(null)
        Find.same([bar.visible, body.noted, motion.open].join(), "false,-1,false", "search closed over open notes")
    }

    function openNotesAgain() {
        named("search").clicked()
        Find.same([field.text, finder.active].join(), "larch,false", "word kept for the next search")
        bar.typingChanged()
    }

    function findNothing() {
        field.text = "zzz"
    }

    function nothing() {
        return !finder.searching && finder.count === 0
    }

    function notesGone() {
        Find.same([bar.count, body.noted, motion.open].join(), "No matches,-1,false", "notes once nothing is found")
        body.enlarged = 2
        flick.contentX = 80
        var marks = Find.named(body, "slideTop")
        Find.same(marks.parent.x + marks.x, 0, "marks start where the zoomed slide starts")
        body.enlarged = 1
        field.text = "larch"
    }

    function holdSlide() {
        body.hold(100, body.top(1) + 60)
    }

    function moveSlide() {
        file.changeSlide("move", "2")
    }

    function searchShut() {
        Find.same([bar.visible, finder.active].join(), "false,false", "search once a slide is held")
        Find.same(Find.named(body, "gap").visible, true, "tools for the held slide")
        named("search").clicked()
        Find.same(bar.visible, true, "search asked for while a slide is held")
        bar.typingChanged()
    }

    function letGo() {
        return body.held < 0
    }

    function stillSearching() {
        Find.same([bar.visible, finder.active].join(), "true,true", "search once the slide is let go")
    }

    function undoShown() {
        return file.canUndo && !file.moving
    }

    function undoGivesWay() {
        headerGivesWay(flick)
        Find.same(Find.named(body, "strip").visible, true, "undo once there is room again")
    }
}
