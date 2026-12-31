// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    steps: [
        { until: opened, check: jump },
        { until: gapOpen, check: jumpArrived },
        { until: gapShut, check: jumpNowhere },
        { until: gapShut, check: openContents },
        { until: contentsShown, check: chooseTitle },
        { until: backOnPage, check: titleInView },
        { until: gapShut, check: jumpFromBelow },
        { until: gapOpen, check: wayBackIsNamed },
        { until: gapShut, check: openShortContents },
        { until: contentsShown, check: currentTitleIsSeen },
        { until: backOnPage, check: tapText },
        { until: writing, check: tapLinkWhileWriting },
        { until: writing, check: stillWriting },
        { until: gapOpen, check: tapLinkWithCaretTools },
        { until: writing, check: writingAgain },
        { until: stoppedWriting, check: openNoteAgain },
        { until: gapOpen, check: holdWithNote },
        { until: wordHeld, check: toolsFitTheirGap },
        { until: wordHeld, check: toolsStayAtTitle }
    ]

    function jump() {
        flick.contentY = 60
        body.forgetAtOnce()
        scrollBefore = flick.contentY
        tap("placeCosts")
        Find.same(flick.contentY > scrollBefore + 300, true, "text scrolled by a jump")
    }

    function jumpArrived() {
        var heading = file.titles().filter(function(title) { return /Costs$/.test(title.text) })[0]
        var y = heading.y * body.zoom - flick.contentY
        Find.same(y >= 0 && y < flick.height / 3, true, "heading near the top after a jump")
        Find.same(motion.at > heading.y * body.zoom, true, "gap below the heading")
        Find.same(Find.named(body, "backWords").text, "Back", "words on the way back from above the first heading")
        Find.same(body.writing, false, "writing after a jump")
        body.front = true
        Find.same(motion.inSight() + " " + Find.named(body, "spotlight").shown, "true false", "page to read after a jump isn't dimmed")
        Find.same(body.titleInView(body.titles()), 5, "current heading after a jump")
        Find.named(body, "tale").item.clicked(null)
        Find.same(Math.abs(flick.contentY - scrollBefore) < 2, true, "place after going back")
    }

    function jumpNowhere() {
        scrollBefore = flick.contentY
        tap("placeGone")
        Find.same(flick.contentY, scrollBefore, "place after a link to nowhere")
        Find.same(body.tale, null, "way back from nowhere")
        Find.same(body.writing, false, "writing after a link to nowhere")
    }

    function openContents() {
        Find.same(page.forwardNavigation, true, "swipe to the contents")
        pageStack.nextPage().width = 540
        pageStack.nextPage().height = 960
        pageStack.navigateForward()
    }

    function chooseTitle() {
        var titles = Find.named(current, "titles")
        Find.same(titles.count, 7, "headings")
        Find.same(current.titles[0].text, "1 Why now", "first heading")
        Find.same(current.current, -1, "current heading above the first one")
        Find.same(Find.named(titles, "noTitles").enabled, false, "words for a document without headings")
        Find.named(titles, "title3").clicked(null)
    }

    function titleInView() {
        var top = file.titles()[3].y * body.zoom - flick.contentY
        Find.same(Math.round(top) >= 0 && Math.round(top) <= Theme.itemSizeMedium, true, "chosen heading at the top")
        Find.same(body.titleInView(body.titles()), 3, "current heading after choosing it")
        Find.same(motion.open, false, "gap after choosing a heading")
    }

    function jumpFromBelow() {
        var title = file.titles()[3]
        file.mark(2, 0, 20, title.y + 5)
        body.open({ kind: "place", place: "Costs" }, 2)
    }

    function wayBackIsNamed() {
        Find.same(Find.named(body, "backWords").text, "Back to “2.1 Lifting the old deck”", "words on the way back")
        Find.named(body, "tale").item.clicked(null)
        Find.same(body.titleInView(body.titles()), 3, "current heading after going back")
        body.goToTitle(6)
    }

    function openShortContents() {
        pageStack.nextPage().height = 260
        pageStack.navigateForward()
    }

    function currentTitleIsSeen() {
        var titles = Find.named(current, "titles")
        Find.same(current.current, 6, "current heading near the end")
        var row = Find.named(titles, "title6")
        var y = row ? row.y - titles.contentY : -1
        Find.same(y >= 0 && y + row.height <= titles.height, true, "current heading in a short list")
        pageStack.navigateBack()
    }

    function tapText() {
        flick.contentY = 0
        body.tap(20 * body.zoom, 20 * body.zoom)
    }

    function tapLinkWhileWriting() {
        tap("mail")
        tap("note1")
    }

    function stillWriting() {
        Find.same(current, page, "page after a tap on a link while writing")
        Find.same(body.tale, null, "note after a tap on its number while writing")
        body.toggleTools()
    }

    function tapLinkWithCaretTools() {
        Find.same(body.caretTools, true, "tools at the caret")
        tap("mail")
        tap("note1")
    }

    function writingAgain() {
        Find.same(current, page, "page after a tap on a link with the tools at the caret")
        Find.same(body.tale, null, "note after a tap on its number with the tools at the caret")
    }

    function stoppedWriting() {
        body.rest()
        return !body.writing && !file.moving && gapShut()
    }

    function holdWithNote() {
        Find.same(body.caretTools, false, "tools at the caret beside a note")
        Find.same(Find.named(body, "caret").visible, false, "caret beside a note")
        var touch = Find.named(body, "touch")
        touch.holding = body.hold(20 * body.zoom, 20 * body.zoom)
        Find.same(touch.holding, true, "word held beside a note")
        touch.holding = false
    }

    function wordHeld() {
        return body.selecting && gapOpen() && !file.moving
    }

    function toolsFitTheirGap() {
        var tools = Find.named(body, "tools")
        Find.same(body.shownTale, null, "note once a word is held")
        Find.same(Find.named(body, "gap").toolsHeight, tools.implicitHeight, "height of the word tools after a note")
        body.goToTitle(3)
    }

    function toolsStayAtTitle() {
        var top = motion.toView(file.titles()[3].y * body.zoom) - flick.contentY
        Find.same(Math.abs(top - motion.inset) < 2, true, "chosen heading while a word is held")
        Find.same(body.titleInView(body.titles()), 3, "current heading while a word is held")
    }
}
