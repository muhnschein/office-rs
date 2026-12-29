// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property var checks: ({ budget: checkBudget, talk: checkTalk, locked: checkLocked })
    property var waiting: ["budget", "talk", "locked"]

    function checkBudget(page, body) {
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
        Find.same(Find.named(body, "copy").copied, "820.00 €", "what the cell shows")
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
        Find.same(!!Find.named(body, "save"), true, "Save in the menu of slides")
        Find.same(body.count, 3, "slides in the list")
        Find.same(body.headerItem.description, "3 slides", "slides in the header")
        Find.same(Math.abs(Find.named(body, "slide").fullWidth - page.width) <= 1, true, "slide fills the width")
        var slide = Find.named(body, "slide")
        Find.same(slide.height, slide.fullHeight, "drawn part of a slide in full sight")
        body.contentY = 50
        Find.same(slide.y + " " + slide.viewY + " " + (slide.fullHeight - slide.height), "50 50 50", "drawn part of a slide half out of sight")
    }

    function checkLocked(page, body) {
        Find.same(body, null, "body of a locked document")
        Find.same(Find.named(page, "problem").text, "Documents with a password can't be opened yet", "problem shown")
        Find.same(Find.named(page, "opening").running, false, "opening sign after a failure")
    }

    function look() {
        waiting = waiting.filter(function(name) {
            var page = pages.itemAt(["budget", "talk", "locked"].indexOf(name)).item
            if (!page || !page.ready && !page.failed)
                return true
            checks[name](page, Find.named(page, "body").item)
            return false
        })
        reachedEnd = waiting.length === 0
    }

    Repeater {
        id: pages

        model: ["budget.xlsx", "talk.pptx", "locked.docx"]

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
