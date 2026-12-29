// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var pageStack: ({ panelSize: 0 })
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property var files: ["letter.docx", "budget.xlsx", "talk.pptx", "locked.docx"]
    readonly property var checks: ({ letter: checkLetter, larger: checkLargerText, largest: checkLargestText, budget: checkBudget, talk: checkTalk, locked: checkLocked })
    readonly property var pageOf: ({ letter: 0, larger: 0, largest: 0, budget: 1, talk: 2, locked: 3 })
    property var seen: ({})
    property var waiting: ["letter", "larger", "largest", "budget", "talk", "locked"]

    function checkLetter(page, body) {
        var copy = Find.named(body, "copy")
        var touch = Find.named(body, "touch")
        var word = 40 * body.zoom
        touch.press(word, word)
        touch.hold(word, word + 2 * Theme.startDragDistance)
        Find.same(copy.copied, "", "words to copy after a slow swipe")
        touch.press(word, word)
        touch.hold(word, word)
        Find.same(copy.copied, "The", "word to copy")
        Find.same(body.marks.length, 1, "marks on one word")
        var handle = Find.named(body, "endHandle")
        handle.movedTo(60 * body.zoom, 200 * body.zoom)
        Find.same(copy.copied.indexOf("The allotment in spring\n"), 0, "passage starts at the held word")
        var motion = Find.named(body, "motion")
        motion.size = 50
        body.tap(motion.at + 10)
        body.hold(40 * body.zoom, motion.at + 10)
        Find.same(copy.copied.indexOf("The allotment in spring\n"), 0, "passage after a tap and a hold on the tools")
        body.tap(motion.at + 60)
        Find.same(copy.copied, "", "words to copy after dropping them")
        checkCrossed(body, copy, "startHandle", [40, 40], [60, 200])
        checkCrossed(body, copy, "endHandle", [60, 200], [40, 40])
    }

    function checkCrossed(body, copy, name, held, other) {
        var handle = Find.named(body, name)
        body.hold(held[0] * body.zoom, held[1] * body.zoom)
        handle.grabbed()
        handle.movedTo(other[0] * body.zoom, other[1] * body.zoom)
        var passage = copy.copied
        Find.same(passage.indexOf("The allotment in spring\n"), 0, "passage after " + name + " crossed the other one")
        handle.grabbed()
        handle.movedTo(held[0] * body.zoom, held[1] * body.zoom)
        Find.same(copy.copied, passage, "passage after " + name + " was taken back")
        body.drop()
    }

    function stretch(body, by, px, py) {
        var fingers = Find.named(body, "fingers")
        fingers.began(px, py)
        fingers.moved(by, px, py)
        return fingers
    }

    function near(found, wanted, what) {
        Find.same(Math.abs(found - wanted) <= 1, true, what + " (" + found + ", expected " + wanted + ")")
    }

    function checkLargerText(page, body) {
        var flick = Find.named(body, "flick")
        var copy = Find.named(body, "copy")
        var motion = Find.named(body, "motion")
        if (seen.zoom === undefined) {
            motion.reset()
            flick.contentY = 400 * body.zoom
            body.hold(60 * body.zoom, 440 * body.zoom)
            seen = { zoom: body.zoom, word: copy.copied, y: flick.contentY }
            Find.same(copy.copied.length > 0, true, "word held before the pinch")
            var fingers = stretch(body, 1.4, 100, 200)
            near(body.zoom / seen.zoom * 100, 140, "text size while two fingers are down, in percent")
            Find.same(page.backNavigation, false, "back swipe during a pinch")
            Find.same(flick.interactive, false, "scrolling during a pinch")
            seen.place = body.firstMark.y * body.zoom - flick.contentY
            fingers.ended()
            Find.same(body.stretching, true, "large page shown until the text is wrapped anew")
            return false
        }
        if (body.stretching)
            return false
        near(body.zoom / seen.zoom * 100, 140, "text size after the pinch, in percent")
        near(body.pageWidth * body.zoom, page.width, "width of the text wrapped anew")
        Find.same(flick.contentX, 0, "sideways place after the pinch")
        Find.same(copy.copied, seen.word, "word held after the pinch")
        near(motion.at, (body.lastMark.y + body.lastMark.height) * body.zoom + Theme.paddingSmall, "gap below the held word")
        Find.same(Math.abs(body.firstMark.y * body.zoom - flick.contentY - seen.place) < 40 * body.zoom, true, "held word stays near its place on screen")
        Find.same(page.backNavigation, true, "back swipe after the pinch")
        return true
    }

    function checkLargestText(page, body) {
        var flick = Find.named(body, "flick")
        if (seen.step === undefined) {
            stretch(body, 100, 100, 200).ended()
            near(body.stretchedZoom, page.width / body.leastPageWidth, "largest text")
            stretch(body, page.width / body.pageWidth / body.zoom, 100, 200).ended()
            Find.same(body.stretching, false, "waiting after a pinch back to the size on screen")
            near(page.textZoom / seen.zoom * 100, 140, "size asked for after a pinch back, in percent")
            flick.contentY = flick.contentHeight - flick.height
            stretch(body, 0.5, 100, 200).ended()
            seen.step = 1
        }
        if (body.stretching || !body.arrived())
            return false
        near(body.zoom / seen.zoom * 100, 70, "size of smaller text, in percent")
        Find.same(flick.contentY <= flick.contentHeight - flick.height, true, "place inside the smaller text")
        var pinch = Find.named(body, "pinch")
        var place = pinch.toContent(pinch.held).y - pinch.seenAt
        near(flick.contentY, Math.min(place, flick.contentHeight - flick.height), "place of the held line in smaller text")
        body.scrollTo(1e9)
        near(flick.contentY, flick.contentHeight - flick.height, "farthest place in the text")
        return true
    }

    function checkBudget(page, body) {
        var letters = Find.named(body, "letters")
        var numbers = Find.named(body, "numbers")
        Find.same(body.title, "budget.xlsx", "title of the sheet")
        Find.same(letters.lines[1].name, "B", "second column")
        Find.same(numbers.lines[2].name, "3", "third row")
        Find.same(numbers.width < page.width / 4, true, "row numbers leave room for the sheet")
        var x = (letters.lines[1].start + 5) * body.zoom
        var y = (numbers.lines[2].start + 5) * body.zoom
        body.hold(x, y)
        Find.same(body.selecting + " " + body.block.name, "true B3", "cell selected by holding it")
        Find.same(letters.current + numbers.current, "B3", "lit column and row")
        body.tap(x, y)
        Find.same(body.mode, "", "selection after a tap beside its tools")
        var sum = (numbers.lines[7].start + 5) * body.zoom
        var touch = Find.named(body, "touch")
        touch.press(x, sum - 2 * Theme.startDragDistance)
        touch.release(x, sum)
        Find.same(body.mode, "", "typing after a swipe that could not scroll")
        touch.press(x, sum)
        touch.move(x, sum + 2 * Theme.startDragDistance)
        touch.release(x, sum)
        Find.same(body.mode, "", "typing after a swipe out and back")
        touch.press(x, sum)
        touch.release(x, sum)
        Find.same(Find.named(body, "line").text, "=SUM(B3:B7)", "formula to type over")
        Find.named(body, "close").clicked(null)
        var grid = Find.named(body, "grid")
        var motion = Find.named(body, "motion")
        motion.reset()
        grid.contentY = 200
        body.hold(x, y)
        Find.same(motion.moving, true, "gap on its way open")
        motion.arrive()
        body.tap(x, motion.at + 10)
        Find.same(body.block.name, "B3", "cell selected after a tap on its tools")
        motion.size = 2 * numbers.chunk * numbers.zoom
        grid.contentY = motion.at + motion.size + 5
        Find.same(numbers.lines[0].name, "1", "first row number looked up below an open gap")
        motion.size = motion.fullSize
        checkLargerSheet(body, grid, motion, numbers)
        grid.locked = Flickable.VerticalFlick
        grid.movementEnded()
        Find.same(grid.locked, Flickable.HorizontalAndVerticalFlick, "ways to scroll after a swipe has ended")
        Find.named(body, "sheets").currentIndex = 1
        Find.same(motion.moving, false, "gap moving after another sheet was chosen")
        Find.same(motion.reserved, 0, "room for the gap on another sheet")
        Find.same(grid.contentY, 0, "scroll position on another sheet")
        Find.same(body.page, 1, "chosen sheet")
        body.tap((letters.lines[1].start + 5) * body.zoom, 5)
        Find.same(Find.named(body, "line").text, "Square", "heading on the second sheet")
    }

    function checkLargerSheet(body, grid, motion, numbers) {
        var zoom = body.zoom
        var at = motion.cut
        grid.contentX = 0
        grid.contentY = 0
        var fingers = stretch(body, 2, numbers.width + 100, 100)
        near(body.zoom, zoom * 2, "sheet zoom")
        near(motion.at, at * zoom * 2, "gap at its row in the larger sheet")
        Find.same(motion.size, motion.fullSize, "height of the gap in the larger sheet")
        near(grid.contentX, 100, "sideways place that keeps the cell under the fingers")
        fingers.moved(0.01, numbers.width + 100, 100)
        near(body.zoom * 100, body.plainZoom * 40, "smallest sheet, in percent")
        Find.same(numbers.lines[0].name, "1", "first row number of the smallest sheet")
        fingers.moved(1, numbers.width + 100, 100)
        fingers.ended()
        near(body.zoom, zoom, "sheet zoom taken back")
    }

    function checkTalk(page, body) {
        Find.same(body.count, 3, "slides in the list")
        Find.same(Find.named(body, "header").description, "3 slides", "slides in the header")
        Find.same(Math.abs(Find.named(body, "slide").fullWidth - page.width) <= 1, true, "slide fills the width")
        var slide = Find.named(body, "slide")
        Find.same(slide.height, slide.fullHeight, "drawn part of a slide in full sight")
        var flick = Find.named(body, "flick")
        var above = body.top(0)
        flick.contentY = above + 50
        Find.same(slide.y + " " + slide.viewY + " " + (slide.fullHeight - slide.height), "50 50 50", "drawn part of a slide half out of sight")
        flick.contentY = 0
        var fingers = stretch(body, 3, 100, above + 50)
        near(body.zoom, body.fit * 3, "zoom of larger slides")
        Find.same(flick.contentX + " " + flick.contentY, "200 100", "place that keeps the slide under the fingers")
        near(slide.fullWidth, page.width * 3, "width of a larger slide")
        fingers.moved(0.1, 100, above + 50)
        fingers.ended()
        Find.same(body.enlarged, 1, "smallest slides fill the width")
        Find.same(flick.contentX + " " + flick.contentWidth, "0 " + page.width, "nothing beside the smallest slides")
        checkTurned(page, body, flick)
        checkPassing(page, body, flick)
    }

    function checkTurned(page, body, flick) {
        flick.contentY = body.top(0) + 0.5 * body.slideHeight
        page.width = 960
        page.height = 540
        near(flick.contentY, body.top(0) + 0.5 * body.slideHeight, "place in the first slide after turning the phone")
        page.width = 540
        page.height = 960
        near(flick.contentY, Math.min(body.top(0) + 0.5 * body.slideHeight, flick.contentHeight - flick.height), "place after turning it back")
    }

    function checkPassing(page, body, flick) {
        page.width = 1600
        page.height = 100
        Find.same(body.atOnce < body.count, true, "fewer slides made than there are")
        for (var slide = 0; slide < body.count; ++slide) {
            flick.contentY = body.top(slide) + 10
            var shown = []
            for (var i = 0; i < flick.contentItem.children.length; ++i) {
                var child = flick.contentItem.children[i]
                var paper = Find.named(child, "slide")
                if (paper && child.y === body.top(slide))
                    shown.push(paper.page)
            }
            Find.same(shown.join(), String(slide), "slides at the place of slide " + slide)
        }
    }

    function checkLocked(page, body) {
        Find.same(body, null, "body of a locked document")
        Find.same(Find.named(page, "problem").text, "Documents with a password can't be opened yet", "problem shown")
        Find.same(Find.named(page, "opening").running, false, "opening sign after a failure")
    }

    function look() {
        waiting = waiting.filter(function(name) {
            var page = pages.itemAt(pageOf[name]).item
            if (!page || !page.ready && !page.failed)
                return true
            if (name === "larger" && waiting.indexOf("letter") >= 0 || name === "largest" && waiting.indexOf("larger") >= 0)
                return true
            return checks[name](page, Find.named(page, "body").item) === false
        })
        reachedEnd = waiting.length === 0
    }

    Repeater {
        id: pages

        model: root.files

        Loader {
            Component.onCompleted: setSource("../../qml/pages/DocumentPage.qml", {
                width: 540, height: 960, path: root.folder + modelData, fileName: modelData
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
