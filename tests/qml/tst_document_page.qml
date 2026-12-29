// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var turned: null
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property var checks: ({ letter: checkLetter, budget: checkBudget, talk: checkTalk, locked: checkLocked })
    property var waiting: ["letter", "budget", "talk", "locked"]

    function comesBack(body, page, x, y, what) {
        body.moveTo(page, x, y)
        var at = body.position()
        Find.same([at.page, Math.round(at.x), Math.round(at.y)].join(" "), [page, x, y].join(" "), what)
    }

    function turn(page, body) {
        var held = { text: "" }
        for (var y = 400; !/^[a-z]{4,}$/.test(held.text); y += 5)
            held = body.document.place(0, 106, y, 106, y)
        body.moveTo(0, 0, held.areas[0].y + 1)
        turned = { body: body, word: held.text, before: body.position().y }
        page.height = 540
        page.width = 960
    }

    function checkTurned() {
        var body = turned.body
        if (Math.abs(body.document.pageWidth(0) - body.document.layoutWidth) > 0.01)
            return
        var y = body.position().y
        var line = body.document.place(0, 0, y + 1, 1000, y + 1).text
        Find.same(line.indexOf(turned.word) >= 0, true, turned.word + " on top after turning, in " + line)
        var header = Find.named(body, "header").height
        var paper = Math.ceil(body.document.pageHeight(0) * body.zoom)
        Find.same(Find.named(body, "flick").contentHeight, header + paper, "height to scroll after turning")
        Find.same(y < turned.before - 20, true, "place moved up in a wider letter")
        turned = null
    }

    function checkLetter(page, body) {
        comesBack(body, 0, 0, 100, "place in a letter")
        var flick = Find.named(body, "flick")
        body.moveTo(0, 0, 1e6)
        Find.same(Math.round(flick.contentY), Math.round(flick.contentHeight - flick.height), "scroll position past the end of a letter")
        comesBack(body, 0, 0, 0, "start of a letter")
        Find.same(flick.contentY, 0, "scroll position at the start of a letter")
        var gap = Find.named(body, "gap")
        var touch = Find.named(body, "touch")
        var word = 40 * body.zoom
        touch.press(word, word)
        touch.hold(word, word + 2 * Theme.startDragDistance)
        Find.same(gap.copied, "", "words to copy after a slow swipe")
        touch.press(word, word)
        touch.hold(word, word)
        Find.same(gap.copied, "The", "word to copy")
        Find.same(body.marks.length, 1, "marks on one word")
        var handle = Find.named(body, "endHandle")
        handle.movedTo(60 * body.zoom, 200 * body.zoom)
        Find.same(gap.copied.indexOf("The allotment in spring\n"), 0, "passage starts at the held word")
        var motion = Find.named(body, "motion")
        motion.size = 50
        body.tap(motion.at + 10)
        body.hold(40 * body.zoom, motion.at + 10)
        Find.same(gap.copied.indexOf("The allotment in spring\n"), 0, "passage after a tap and a hold on the tools")
        body.tap(motion.at + 60)
        Find.same(gap.copied, "", "words to copy after dropping them")
        checkCrossed(body, gap, "startHandle", [40, 40], [60, 200])
        checkCrossed(body, gap, "endHandle", [60, 200], [40, 40])
        turn(page, body)
    }

    function checkCrossed(body, gap, name, held, other) {
        var handle = Find.named(body, name)
        body.hold(held[0] * body.zoom, held[1] * body.zoom)
        handle.grabbed()
        handle.movedTo(other[0] * body.zoom, other[1] * body.zoom)
        var passage = gap.copied
        Find.same(passage.indexOf("The allotment in spring\n"), 0, "passage after " + name + " crossed the other one")
        handle.grabbed()
        handle.movedTo(held[0] * body.zoom, held[1] * body.zoom)
        Find.same(gap.copied, passage, "passage after " + name + " was taken back")
        body.drop()
    }

    function checkBudget(page, body) {
        comesBack(body, 1, 0, 300, "place on the second sheet")
        body.moveTo(0, 0, 1e6)
        var sheet = Find.named(body, "grid")
        Find.same(sheet.contentY, sheet.contentHeight - sheet.height, "scroll position past the end of a sheet")
        body.moveTo(0, 0, 0)
        var gap = Find.named(body, "gap")
        var letters = Find.named(body, "letters")
        var numbers = Find.named(body, "numbers")
        Find.same(body.title, "budget.xlsx", "title of the sheet")
        Find.same(letters.lines[1].name, "B", "second column")
        Find.same(numbers.lines[2].name, "3", "third row")
        Find.same(numbers.width < page.width / 4, true, "row numbers leave room for the sheet")
        var x = (letters.lines[1].start + 5) * body.zoom
        var y = (numbers.lines[2].start + 5) * body.zoom
        body.hold(x, y)
        Find.same(gap.place, "B3", "cell named in the gap")
        Find.same(gap.content, "820", "what the cell holds")
        Find.same(gap.copied, "820.00 €", "what the cell shows")
        Find.same(letters.current + numbers.current, "B3", "lit column and row")
        var sum = (numbers.lines[7].start + 5) * body.zoom
        var touch = Find.named(body, "touch")
        touch.press(x, sum - 2 * Theme.startDragDistance)
        touch.release(x, sum)
        Find.same(gap.place, "B3", "cell held after a swipe that could not scroll")
        touch.press(x, sum)
        touch.move(x, sum + 2 * Theme.startDragDistance)
        touch.release(x, sum)
        Find.same(gap.place, "B3", "cell held after a swipe out and back")
        touch.press(x, sum)
        touch.release(x, sum)
        Find.same(gap.content, "=SUM(B3:B7)", "formula in the gap")
        body.hold(x, sum)
        Find.same(body.held, undefined, "cell held after a second tap")
        var grid = Find.named(body, "grid")
        var motion = Find.named(body, "motion")
        grid.contentY = 200
        body.hold(x, y)
        Find.same(motion.moving, true, "gap on its way open")
        motion.size = 50
        body.tap(x, motion.at + 10)
        Find.same(gap.place, "B3", "cell held after a tap on its tools")
        Find.same(!!body.held, true, "cell still held after a tap on its tools")
        motion.size = numbers.chunk
        grid.contentY = motion.at + motion.size + 5
        Find.same(numbers.lines[0].name, "1", "first row number looked up below an open gap")
        grid.locked = Flickable.VerticalFlick
        grid.movementEnded()
        Find.same(grid.locked, Flickable.HorizontalAndVerticalFlick, "ways to scroll after a swipe has ended")
        Find.named(body, "sheets").currentIndex = 1
        Find.same(motion.moving, false, "gap moving after another sheet was chosen")
        Find.same(motion.reserved, 0, "room for the gap on another sheet")
        Find.same(grid.contentY, 0, "scroll position on another sheet")
        Find.same(body.page, 1, "chosen sheet")
        body.hold((letters.lines[1].start + 5) * body.zoom, 5)
        Find.same(gap.content, "Square", "heading on the second sheet")
    }

    function checkTalk(page, body) {
        Find.same(body.count, 3, "slides in the list")
        Find.same(body.headerItem.description, "3 slides", "slides in the header")
        Find.same(Math.abs(Find.named(body, "slide").fullWidth - page.width) <= 1, true, "slide fills the width")
        var slide = Find.named(body, "slide")
        Find.same(slide.height, slide.fullHeight, "drawn part of a slide in full sight")
        body.contentY = 50
        Find.same(slide.y + " " + slide.viewY + " " + (slide.fullHeight - slide.height), "50 50 50", "drawn part of a slide half out of sight")
        comesBack(body, 1, 0, 20, "place just under the top of a slide")
        comesBack(body, 1, 0, -30, "place just above a slide")
        body.moveTo(2, 0, 200)
        var end = body.contentY
        Find.same(Math.round(end), Math.round(body.originY + body.contentHeight - body.height), "scroll position past the last slide")
        var at = body.position()
        body.moveTo(0, 0, 0)
        body.moveTo(at.page, at.x, at.y)
        Find.same(Math.round(body.contentY), Math.round(end), "scroll position back at the last slide")
    }

    function checkLocked(page, body) {
        Find.same(body, null, "body of a locked document")
        Find.same(Find.named(page, "problem").text, "Documents with a password can't be opened yet", "problem shown")
        Find.same(Find.named(page, "opening").running, false, "opening sign after a failure")
    }

    function look() {
        waiting = waiting.filter(function(name) {
            var page = pages.itemAt(["letter", "budget", "talk", "locked"].indexOf(name)).item
            if (!page || !page.ready && !page.failed)
                return true
            checks[name](page, Find.named(page, "body").item)
            return false
        })
        if (turned)
            checkTurned()
        reachedEnd = waiting.length === 0 && !turned
    }

    Repeater {
        id: pages

        model: ["letter.docx", "budget.xlsx", "talk.pptx", "locked.docx"]

        Loader {
            Component.onCompleted: setSource("../../qml/pages/DocumentPage.qml", {
                width: 540, height: modelData === "talk.pptx" ? 480 : 960, path: root.folder + modelData, fileName: modelData
            })
        }
    }
    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: root.look()
    }
}
