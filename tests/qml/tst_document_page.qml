// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property var checks: ({ letter: checkLetter, budget: checkBudget, talk: checkTalk, locked: checkLocked, notes: checkNotes, values: checkValues, old: checkOld, damaged: checkDamaged })
    readonly property var names: ["letter", "budget", "talk", "locked", "notes", "values", "old", "damaged"]
    property var waiting: names

    function checkLetter(page, body) {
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
    }

    function checkLocked(page, body) {
        Find.same(body, null, "body of a locked document")
        Find.same(Find.named(page, "problem").text, "Documents with a password can't be opened yet", "problem shown")
        Find.same(Find.named(page, "opening").running, false, "opening sign after a failure")
    }

    function checkNotes(page, body) {
        var note = Find.named(body, "note")
        Find.same(note.text, "Comments, footnotes, headers and footers of this file are not shown", "note on a text")
        Find.same(note.height > note.implicitHeight, true, "room for the note")
        var end = note.mapToItem(body, 0, note.height).y
        Find.same(Find.named(body, "touch").mapToItem(body, 0, 0).y, end, "text starts below the note")
        Find.same(-Find.named(body, "paper").viewY, end, "drawing starts below the note")
        var touch = Find.named(body, "touch")
        var gap = Find.named(body, "gap")
        touch.press(20 * body.zoom, 15 * body.zoom)
        touch.hold(20 * body.zoom, 15 * body.zoom)
        Find.same(gap.copied, "Beekeeping", "word under the finger below a note")
    }

    function checkValues(page, body) {
        var note = Find.named(body, "note")
        Find.same(note.text.indexOf("Only values"), 0, "note on an ods")
        Find.same(note.height > note.implicitHeight, true, "room for the note on an ods")
        var letters = Find.named(body, "letters")
        Find.same(letters.y >= note.mapToItem(body, 0, note.height).y, true, "sheet starts below the note")
        var head = note.parent
        var title = head.children[0]
        Find.same(title.title, "budget.ods", "title above the note")
        Find.same(head.height, title.height + note.height, "header with the note below the title")
        body.turned = true
        Find.same(head.height, Math.max(title.height, note.height), "header with the note beside the title")
        Find.same(title.x, note.x + note.width, "title starts after the note")
        Find.same(title.x + title.width, head.width, "title ends at the edge")
        Find.same(note.y >= 0 && note.y + note.implicitHeight <= head.height, true, "whole note in the header")
    }

    function checkOld(page, body) {
        Find.same(body.count, 2, "slides of an old presentation")
        var note = Find.named(body.headerItem, "note")
        Find.same(note.text + note.height, "0", "note on slides that are shown whole")
    }

    function checkDamaged(page, body) {
        var note = Find.named(body.headerItem, "note")
        Find.same(note.text, "Some parts of this file can't be shown", "note on slides")
        Find.same(note.height > note.implicitHeight, true, "room for a note on slides")
    }

    function look() {
        waiting = waiting.filter(function(name) {
            var page = pages.itemAt(names.indexOf(name)).item
            if (!page || !page.ready && !page.failed)
                return true
            checks[name](page, Find.named(page, "body").item)
            return false
        })
        reachedEnd = waiting.length === 0
    }

    Repeater {
        id: pages

        model: ["letter.docx", "budget.xlsx", "talk.pptx", "locked.docx", "notes.odt", "budget.ods", "talk.ppt", "damaged.pptx"]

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
