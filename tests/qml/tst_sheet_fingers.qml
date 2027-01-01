// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtTest 1.0
import Sailfish.Silica 1.0
import "find.js" as Find

OpenedSheet {
    property real numbersWidth
    property real rowBelow

    function press(handle) {
        finger.mousePress(handle, handle.width / 2, handle.height / 2, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(handle.pressed, true, "handle under the finger")
    }

    function pullOff(handle) {
        finger.mouseMove(handle, handle.width / 2, handle.height / 2 + Theme.startDragDistance + 1, -1, Qt.LeftButton)
        Find.same(handle.held, true, "handle after the finger moved")
    }

    function moveTo(handle, px, py) {
        finger.mouseMove(Find.named(body, "touch"), px + handle.grabX, py + handle.grabY + Theme.paddingMedium, -1, Qt.LeftButton)
    }

    function moveStraight(handle, x, name) {
        var beside = handle.grabY + (handle.above ? -1 : 1) * Theme.paddingMedium
        finger.mouseMove(Find.named(body, "touch"), x, middle(name).y + beside, -1, Qt.LeftButton)
    }

    function lift(handle) {
        finger.mouseRelease(handle, 0, 0, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(handle.pressed || handle.held, false, "handle after the finger left")
    }

    function narrowColumn() {
        file.changeArea(0, "B3", "columnWidth", "6")
    }

    function narrowed() {
        if (file.working)
            return false
        Find.same(file.block(0, "B3", "B3").columnWidth, 6, "width that leaves the handles on the screen")
    }

    function stretching() {
        var grid = Find.named(body, "grid")
        if (body.block.name !== "B3") {
            page.visible = true
            grid.contentX = 0
            hold("B3")
            motion.arrive()
        }
        if (body.headHeight !== body.headRoom)
            return false
        var handle = Find.named(body, "endHandle")
        var middleOf = handle.x + handle.width / 2
        press(handle)
        Find.same(motion.open, true, "gap under a finger that rests on a handle")
        body.front = true
        Find.same(Find.named(body, "spotlight").shown, true, "everything but the cells dimmed behind the tools")
        pullOff(handle)
        Find.same(motion.open, false, "gap while a handle is dragged")
        Find.same(Find.named(body, "spotlight").shown, false, "dimmed sheet while a handle is dragged")
        Find.same(page.backNavigation, false, "way back while a handle is held")
        motion.arrive()
        moveStraight(handle, middleOf, "B5")
        Find.same(body.block.name, "B3:B5", "cells after dragging a handle straight down")
        near(body.insetIn({ width: 4 }), 2 * body.zoom, "place in a narrow column that a handle points at")
        var to = middle("C4")
        moveTo(handle, to.x, to.y)
        Find.same(body.block.name, "B3:C4", "cells under the held handle")
        grid.contentX = grid.contentWidth - grid.width - 200
        grid.contentY = grid.contentHeight - grid.height - 200
        moveTo(handle, grid.contentX + grid.width - 5, grid.contentY + grid.height - 5)
        Find.same(body.pull + " " + (body.pullAside > 0.5), "1 true", "way the sheet goes under the finger")
    }

    function scrolling() {
        var grid = Find.named(body, "grid")
        if (!grid.atYEnd || !grid.atXEnd)
            return false
        Find.same(body.to, body.nameAt(grid.contentX + grid.width - 5, grid.contentY + grid.height - 5), "cell under the finger at the end of the sheet")
        lift(Find.named(body, "endHandle"))
        Find.same(body.pull + " " + body.pullAside, "0 0", "way the sheet goes after the finger left")
        Find.same(page.backNavigation, true, "way back after the finger left")
        Find.same(Find.named(body, "summary").sum, file.sum(0, body.block.name), "sum of the cells chosen with the handle")
    }

    function letGo() {
        if (!motion.open)
            return false
        motion.arrive()
        body.drop()
        motion.reset()
        Find.named(body, "grid").contentX = 0
        Find.named(body, "grid").contentY = 0
    }

    function stretchingUp() {
        hold("B5")
        motion.arrive()
        var handle = Find.named(body, "startHandle")
        var middleOf = handle.x + handle.width / 2
        press(handle)
        pullOff(handle)
        motion.arrive()
        moveStraight(handle, middleOf - 5, "B4")
        Find.same(body.block.name, "B4:B5", "cells after dragging the upper handle up, a little aslant")
        lift(handle)
        body.drop()
        motion.reset()
    }

    function widenPointed() {
        tap("H9")
        motion.arrive()
        Find.named(body, "grid").contentX = 0
        field.put("=", 1)
        tap("B3")
        var handle = Find.named(body, "pointHandle")
        var middleOf = handle.x + handle.width / 2
        press(handle)
        pullOff(handle)
        moveStraight(handle, middleOf, "B4")
        Find.same(field.text, "=B3:B4", "cells after dragging the handle of a formula straight down")
        var to = middle("C5")
        moveTo(handle, to.x, to.y)
        Find.same(field.text, "=B3:C5", "cells under the handle in a formula")
        to = middle("C4")
        moveTo(handle, to.x, to.y)
        Find.same(field.text, "=B3:C4", "fewer cells under the handle in a formula")
        lift(handle)
        body.drop()
    }

    function sortedColumn() {
        body.select("B3")
        body.grab(true)
        body.to = "C5"
        body.grab(false)
        Find.named(body, "open-more").clicked(null)
        Find.same(more.column, "B", "column to sort by after dragging both ends")
        more.destroy()
        body.to = "C4"
        Find.named(body, "open-more").clicked(null)
        Find.same(more.column, "C", "column to sort by without the cell held first")
        more.destroy()
        body.drop()
    }

    function listed() {
        var line = Find.named(body, "line")
        tap("B3")
        pad.more()
        line.deselect()
        more.picked("ABS")
        Find.same(field.text, "=ABS(", "function from the list in place of the old number")
        field.cancelled()
        tap("B3")
        pad.more()
        line.deselect()
        body.wake()
        pad.key("2")
        Find.same(field.text, "2", "digit in place of the old number after a look at the list")
        field.cancelled()
        more.destroy()
    }

    function narrower() {
        motion.arrive()
        Find.named(body, "grid").contentX = 0
        Find.named(body, "grid").contentY = 0
        body.turned = true
        body.select("B3")
        motion.arrive()
        var gap = Find.named(body, "gap")
        var handle = Find.named(body, "endHandle")
        var across = handle.x + handle.width / 2 - gap.x
        finger.mousePress(gap, across, gap.paperAbove + 2, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(gap.height > gap.paperAbove + 2 && !handle.pressed, true, "sign under the last cell free of its dot")
        finger.mouseRelease(gap, across, -200, Qt.LeftButton, Qt.NoModifier, -1)
        finger.mousePress(gap, across, gap.paperAbove - 2, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(handle.pressed, true, "dot of the last cell just above the signs")
        finger.mouseRelease(gap, across, gap.paperAbove - 2, Qt.LeftButton, Qt.NoModifier, -1)
        body.drop()
        motion.arrive()
        body.type("C3")
    }

    function lettersAsked() {
        if (pad.shown < 1)
            return false
        pad.letters()
    }

    function aboveTheLetters() {
        var desk = Find.named(body, "desk")
        if (pad.shown > 0 || desk.shown < 1)
            return false
        Find.same(body.typing && field.letters, true, "keyboard of the phone in place of the pad")
        near(desk.y + desk.height, body.height, "formula right on the keyboard")
        field.letters = false
    }

    function aboveThePad() {
        var grid = Find.named(body, "grid")
        var desk = Find.named(body, "desk")
        if (pad.height < pad.fullSize || desk.height < desk.fullHeight || body.headHeight !== body.headRoom || motion.moving)
            return false
        near(grid.width + Find.named(body, "numbers").width, body.width, "sheet as wide as the turned phone")
        near(desk.y + desk.height, pad.y, "formula right on the pad")
        near(grid.mapToItem(desk, 0, grid.height).y, 0, "sheet right above the formula")
        Find.same(motion.size, 0, "gap in the sheet while typing")
        var place = body.cellArea.y * body.zoom
        Find.same(place >= grid.contentY && place + body.cellArea.height * body.zoom <= grid.contentY + grid.height, true, "typed cell in sight above the formula")
        var sign = Find.named(body, "busy")
        var letters = Find.named(body, "letters")
        var numbers = Find.named(body, "numbers")
        Find.same(sign.x >= 0 && sign.x + sign.width <= numbers.width && sign.y >= 0 && sign.y + sign.height <= letters.y + letters.height, true,
                  "busy sign in the corner of the sheet")
        field.cancelled()
        var note = Find.named(body, "note")
        note.note = "parts-missing"
        Find.same(strip.shown + " " + (note.height > 0), "true true", "undo and note in a turned sheet")
        Find.same(strip.mapToItem(body, 0, strip.height).y <= note.mapToItem(body, 0, 0).y, true, "undo above the note")
        note.note = ""
        body.turned = false
    }

    function copyingTwo() {
        ownCopy.awake = true
        file.changeCell(0, "J1", "5")
        file.changeCell(0, "K1", "=J1*2")
        file.changeArea(0, "L1", "number", "@")
        body.select("J1")
        body.to = "K1"
        use("copy")
    }

    function pastingOwn() {
        if (ownCopy.step > 0 || file.working)
            return false
        Find.same(ownCopy.text === Clipboard.text && ownCopy.text !== "", true, "text of the copy is known")
        Clipboard.text = "other"
        ownCopy.text = "other"
        body.select("J3")
        use("paste")
    }

    function pastingUnanswered() {
        if (body.blocked)
            return false
        Find.same(shows("K3").input, "=J3*2", "own copy although its text differs")
        ownCopy.text = ""
        ownCopy.ask(99)
        body.select("J4")
        use("paste")
    }

    function pastedOwn() {
        if (body.blocked)
            return false
        Find.same(shows("K4").input, "=J4*2", "own copy before its text is known")
        file.cellsCopied(98, "earlier")
        Find.same(ownCopy.step + " " + Clipboard.text, "99 earlier", "clipboard after an earlier copy")
        file.answered(98, "no")
        Find.same(ownCopy.step + " " + ownCopy.text, "99 earlier", "copy after another step was refused")
        file.answered(99, "no")
        Find.same(ownCopy.step + " " + ownCopy.text, "0 earlier", "copy that was refused")
        ownCopy.ask(100)
        Clipboard.text = "newer"
        Find.same(ownCopy.isNewest(), false, "own copy after something newer was copied elsewhere")
        file.cellsCopied(100, "slow")
        Find.same(Clipboard.text + " " + ownCopy.step + ownCopy.text, "newer 0", "clipboard after a copy that came too late")
        ownCopy.ask(101)
        ownCopy.ask(102)
        ownCopy.awake = false
        file.cellsCopied(101, "first")
        Find.same(Clipboard.text, "newer", "clipboard while another app is in sight")
        ownCopy.awake = true
        Find.same(Clipboard.text + " " + ownCopy.step, "first 102", "clipboard after coming back")
        file.cellsCopied(102, "second")
        Find.same(Clipboard.text + " " + ownCopy.step, "second 0", "clipboard after the second of two copies")
        ownCopy.ask(103)
        ownCopy.awake = false
        file.cellsCopied(103, "slow")
        Clipboard.text = "newer"
        ownCopy.awake = true
        Find.same(Clipboard.text + ownCopy.text, "newer", "clipboard after copying in another app")
    }

    function plainText() {
        body.type("L1")
        field.put("=> B3", 5)
        Find.same(body.references.length + " " + body.question, "0 0", "formula in a cell for text")
        field.put("=", 1)
        tap("B3")
        Find.same(field.place, "B3", "cell after leaving one for text")
        field.cancelled()
    }

    function plainTextKept() {
        if (file.working)
            return false
        Find.same(shows("L1").input, "=", "text that starts as a formula does")
    }

    function tallRow() {
        numbersWidth = Find.named(body, "numbers").width
        rowBelow = file.block(0, "A6", "A6").area.y
        file.changeCell(0, "A5", "one\ntwo\nthree")
        file.changeCell(0, "A123456", "1")
    }

    function tallRowShown() {
        if (file.working)
            return false
        var numbers = Find.named(body, "numbers")
        var area = file.block(0, "A6", "A6").area
        Find.same(area.y > rowBelow, true, "row moved down by a taller one")
        near(label(numbers, "6").middle, area.y + area.height / 2, "number of the row below a taller one")
        Find.same(numbers.width > numbersWidth, true, "room for longer row numbers")
    }

    function higherThanTheScreen() {
        file.changeCell(0, "A5", new Array(60).join("line\n"))
    }

    function toolsAboveIt() {
        if (file.working)
            return false
        var grid = Find.named(body, "grid")
        var gap = Find.named(body, "gap")
        grid.contentX = 0
        grid.contentY = 0
        body.select("A5")
        motion.arrive()
        near(motion.at, file.block(0, "A5", "A5").area.y * body.zoom, "tools right above a cell higher than the screen")
        finger.mousePress(gap, 30, gap.height - 10, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(Find.named(body, "startHandle").pressed, false, "sign above the first cell free of its dot")
        finger.mouseRelease(gap, 30, gap.height - 10, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(Find.named(body, "tools").open, "number", "number formats asked for right above the cell")
        body.drop()
        motion.arrive()
        motion.reset()
    }

    function pinching() {
        body.select("B3")
        motion.arrive()
        Find.named(body, "pinch").active = true
        motion.close()
        motion.arrive()
        body.openTools()
        Find.same(motion.open, false, "tools during a pinch")
        Find.named(body, "pinch").active = false
    }

    function toolsBack() {
        if (!motion.open)
            return false
        motion.arrive()
        body.drop()
        motion.reset()
    }

    steps: [
        narrowColumn, narrowed, stretching, scrolling, letGo, stretchingUp, widenPointed, sortedColumn, listed, narrower, lettersAsked,
        aboveTheLetters, aboveThePad, copyingTwo, pastingOwn, pastingUnanswered, pastedOwn, plainText,
        plainTextKept, tallRow, tallRowShown, higherThanTheScreen, toolsAboveIt, pinching, toolsBack
    ]

    TestEvent {
        id: finger
    }
}
