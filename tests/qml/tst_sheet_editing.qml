// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import QtTest 1.0
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/document"
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property Item more
    property real plainWidth
    property int newWidth
    property int inserted
    property int heaped
    property string cutText
    property var pageStack: ({
        panelSize: 0,
        push: function(url, properties) {
            root.more = Qt.createComponent(url).createObject(root, properties)
            return root.more
        },
        pop: function() { root.more = null }
    })
    property real numbersWidth
    property real rowBelow
    property var steps: [
        typing, pointing, asking, answered, mistakes, nextCell, lastCell, columnInSight, selecting, tallSelection,
        dragging, pulling, colouring, making, widening, narrowed, refused, inserting, busy, undoing, leaving,
        copying, cutting, pasting, sorting, deletingRows, summing, summed, stretching, scrolling,
        letGo, stretchingUp, widenPointed, sortedColumn, listed, narrower, lettersAsked, aboveTheLetters, aboveThePad, copyingTwo, pastingOwn, pastingUnanswered, pastedOwn, plainText, plainTextKept,
        tallRow, tallRowShown, higherThanTheScreen, toolsAboveIt, pinching, toolsBack, working, workDone, otherSheet, rowsSheet, locked
    ]
    readonly property var page: loader.item
    readonly property var body: page && page.ready ? Find.named(page, "body").item : null
    readonly property var field: body ? Find.named(body, "field") : null
    readonly property var pad: body ? Find.named(body, "pad") : null
    readonly property var motion: body ? Find.named(body, "motion") : null
    readonly property var ownCopy: body ? Find.named(body, "ownCopy") : null
    readonly property var strip: body ? Find.named(body, "strip") : null
    readonly property var bar: body ? Find.named(body, "bar") : null
    readonly property var file: body ? body.document : null

    function middle(name) {
        var area = file.block(0, name, name).area
        return { x: (area.x + area.width / 2) * body.zoom, y: motion.toView((area.y + area.height / 2) * body.zoom) }
    }

    function tap(name) {
        var at = middle(name)
        body.tap(at.x, at.y)
    }

    function label(item, text) {
        for (var i = 0; i < item.children.length; ++i) {
            var child = item.children[i]
            var found = child.line && child.text === text ? child : label(child, text)
            if (found)
                return found
        }
        return null
    }

    function hold(name) {
        var at = middle(name)
        body.hold(at.x, at.y)
    }

    function under(name) {
        var area = file.block(body.page, name, name).area
        return (area.y + area.height) * body.zoom
    }

    function near(found, wanted, what) {
        Find.same(Math.abs(found - wanted) < 1, true, what + " (" + found + ", expected " + wanted + ")")
    }

    function frames() {
        var found = 0
        var beside = Find.named(body, "typed").parent.children
        for (var i = 0; i < beside.length; ++i)
            found += beside[i].objectName === "reference" && beside[i].area ? 1 : 0
        return found
    }

    function clear(item) {
        for (var above = item.parent; above !== body; above = above.parent) {
            if (above.opacity === 0)
                return false
        }
        return true
    }

    function use(name) {
        Find.named(body, "tools").tool(name, "")
    }

    function shows(name) {
        var area = file.block(0, name, name).area
        var x = area.x + area.width / 2
        var y = area.y + area.height / 2
        return file.place(0, x, y, x, y)
    }

    function typing() {
        Find.same(pad.open, false, "pad before a cell is tapped")
        tap("B3")
        Find.same(body.typing + " " + field.place, "true B3", "cell to type in")
        Find.same(pad.open, true, "pad after a tap")
        Find.same(body.headRoom, bar.height, "room for undo while typing")
        Find.same(strip.shown, false, "undo before any change")
        Find.same(field.text, "820", "what the cell holds")
        Find.same(page.unsaved + " " + Find.named(body, "save").enabled, "false false", "something to save before typing")
        pad.key("1")
        pad.key("0")
        Find.same(field.text, "10", "digits typed over the old number")
        Find.same(file.unsaved + " " + page.unsaved, "false true", "typed digits count as unsaved")
        Find.same(Find.named(body, "save").enabled, true, "Save while a cell is typed in")
        Find.same(body.question, 0, "question about a plain number")
        body.accept()
        Find.same(field.place, "B4", "cell after enter")
        Find.same(shows("B3").input, "820", "number in the document while the change is on its way")
        tap("B3")
        Find.same(field.text, "10", "typed number before the document has it")
        Find.same(file.working, true, "change on its way")
    }

    function pointing() {
        if (file.working)
            return false
        Find.same(shows("B3").input, "10", "typed number")
        tap("B9")
        pad.key("=")
        tap("B9")
        Find.same(field.text, "=", "formula after a tap on its own cell")
        field.put("=Rows!B3", 8)
        Find.same(frames(), 0, "frames around a cell of another sheet")
        field.put("=B3", 3)
        Find.same(frames(), 1, "frames around a cell of this sheet")
        field.put("=", 1)
        tap("B3")
        Find.same(field.text, "=B3", "cell put into the formula")
        Find.same(field.place, "B9", "cell being typed in after pointing at another")
        tap("C3")
        Find.same(field.text, "=C3", "next cell in place of the last")
        pad.key("+")
        tap("B3")
        Find.same(body.references.length, 2, "cells the formula names")
        var handle = Find.named(body, "pointHandle")
        Find.same(!!handle.area, true, "handle to widen the last cell")
        near((handle.area.y + handle.area.height) * body.zoom, under("B3"), "bottom of the handle's cell")
        body.pointAt("B3:B5")
        Find.same(field.text, "=C3+B3:B5", "area in place of the last cell")
        Find.same(body.pointedCell, "B3", "cell the area grows from")
        near(handle.area.x, file.block(0, "B3", "B5").area.x + file.block(0, "B3", "B5").area.width, "side of the handle")
        near((handle.area.y + handle.area.height) * body.zoom, under("B5"), "bottom of the handle's area")
        body.pointAt("B3")
        Find.same(body.commit(), true, "sound formula")
        Find.same(file.working, true, "formula on its way")
        Find.same(body.pending, false, "formula still to be taken")
        pad.letters()
        Find.same(pad.open + " " + field.letters, "false true", "pad while the keyboard is asked for")
        body.drop()
        Find.same(field.letters, false, "keyboard asked for after typing")
        Find.same(field.editing, false, "field in use after typing")
        tap("D3")
        Find.same(field.text + " " + body.references.length, "=B3+C3 2", "cells of a formula that was only opened")
        tap("B7")
        Find.same(field.place, "B7", "cell after a tap beside an opened formula")
        body.tap(file.pageWidth(0) * body.zoom + 20, 20)
        Find.same(field.place, "B7", "cell after a tap beside the sheet")
        body.drop()
    }

    function asking() {
        if (file.working)
            return false
        Clipboard.text = "kept"
        tap("B9")
        field.put("=1+2", 4)
    }

    function answered() {
        if (field.result === "")
            return false
        Find.same(field.result, "3", "result beside the formula")
        file.told(body.question - 1, "older")
        file.told(body.question + 1, "newer")
        Find.same(field.result + " " + Clipboard.text, "3 kept", "result after answers to other questions")
        field.put("5", 1)
        Find.same(field.result, "", "result beside a plain number")
        body.drop()
    }

    function mistakes() {
        Find.same(shows("B9").input, "=C3+B3", "formula in its cell")
        var before = file.lastStep
        tap("B9")
        pad.word("SUM")
        Find.same(field.text, "=SUM(", "function put in")
        body.accept()
        Find.same(field.place, "B9", "cell after a formula with a mistake")
        Find.same(field.problem.indexOf("Check the values: SUM("), 0, "values asked for (" + field.problem + ")")
        hold("C3")
        Find.same(body.typing, true, "still typing after holding another cell")
        field.problem = ""
        page.saveAndLeave()
        Find.same(field.problem.length > 0, true, "mistake is told on leaving")
        Find.same(page.shown + " " + file.saving, "true false", "sheet stays when a formula has a mistake")
        field.problem = ""
        Find.named(body, "save").clicked()
        Find.same(field.problem.length > 0, true, "mistake is told on saving")
        Find.same(file.saving, false, "saving with a mistake")
        field.problem = ""
        Find.named(strip, "undo").clicked(null)
        Find.same(field.problem.length > 0, true, "mistake is told on undo")
        Find.same(body.blocked, false, "taps held back by an undo that was not sent")
        body.show(1)
        Find.same(body.page + " " + body.typing, "0 true", "sheet after a formula with a mistake")
        field.put("=1+)", 4)
        tap("C3")
        Find.same(field.place, "B9", "cell after a tap that can't go into the formula")
        Find.same(field.problem, "There is a mistake in this formula", "mistake told on a tap")
        field.cancelled()
        Find.same(body.mode + pad.open, "false", "typing after the cross")
        Find.same(file.working, false, "nothing sent for a mistake")
        Find.same(file.lastStep, before, "last step after a mistake")
        tap("B4")
        Find.same(field.problem, "", "mistake told in the next cell")
        body.drop()
    }

    function nextCell() {
        motion.arrive()
        tap("B3")
        motion.arrive()
        Find.same(motion.open, true, "gap while typing")
        near(motion.at, under("B3"), "gap below the row")
        body.accept()
        Find.same(motion.moving, false, "gap opens anew for the next row")
        near(motion.at, under("B4"), "gap below the next row")
        Find.same(file.working, false, "nothing sent for an unchanged cell")
        body.drop()
        Find.same(motion.open, false, "gap after typing")
        motion.arrive()
        var grid = Find.named(body, "grid")
        grid.contentY = 0
        tap("B1")
        motion.arrive()
        body.accept()
        Find.same(body.cell + " " + grid.contentY, "A2 0", "first row in sight after enter")
        body.type("B5")
        motion.arrive()
        grid.contentY = motion.at - 100
        body.accept()
        Find.same(body.cell, "B6", "cell after enter further down")
        near(motion.at - grid.contentY, 100 - motion.lift, "place of the gap after enter")
        body.drop()
    }

    function lastCell() {
        var end = file.pageHeight(0) - 1
        body.type("B" + file.rows(0, end, end)[0].name)
        Find.same(body.typing, true, "typing in the last row")
        body.accept()
        Find.same(body.mode, "", "typing after enter in the last row")
        motion.reset()
    }

    function columnInSight() {
        var grid = Find.named(body, "grid")
        body.type("F3")
        var area = file.block(0, "F3", "F3").area
        near(grid.contentX, (area.x + area.width) * body.zoom - grid.width, "place that shows a column on the right")
        body.type("E3")
        near(grid.contentX, (area.x + area.width) * body.zoom - grid.width, "place with the column in sight")
        body.type("A3")
        Find.same(grid.contentX, 0, "place that shows the first column")
        body.zoom = 3 * body.plainZoom
        body.type("B3")
        near(grid.contentX, file.block(0, "B3", "B3").area.x * body.zoom, "place that shows the start of a wide column")
        body.zoom = body.plainZoom
        body.drop()
        motion.reset()
        grid.contentX = 0
        grid.contentY = 0
    }

    function selecting() {
        motion.arrive()
        tap("C3")
        motion.arrive()
        Find.named(body, "tools").open = "colour"
        Find.named(body, "summary").sum = "older"
        hold("B3")
        Find.same(body.block.name + " " + Find.named(body, "tools").wanted, "B3 true", "selected cell and its tools")
        Find.same(Find.named(body, "tools").open, "", "set in the gap for newly selected cells")
        Find.same(pad.open + " " + field.editing, "false false", "pad and field while cells are selected")
        Find.same(Find.named(body, "summary").sum, "", "sum of a single cell")
        motion.arrive()
        near(motion.at, under("B3"), "gap below the selected cell")
        body.hold(5, motion.at + 10)
        Find.same(body.block.name, "B3", "cell selected after holding its tools")
    }

    function tallSelection() {
        var grid = Find.named(body, "grid")
        var tools = Find.named(body, "tools")
        var last = file.rows(0, file.pageHeight(0) - 1, file.pageHeight(0) - 1)[0].name
        motion.reset()
        grid.contentY = 0
        body.to = "B" + last
        body.openTools()
        motion.arrive()
        Find.same(motion.at < under("B" + last), true, "gap inside a tall selection")
        Find.same(motion.at > under("B3"), true, "gap below its first row")
        Find.same(motion.at + motion.size <= grid.contentY + motion.room, true, "tools of a tall selection in sight")
        var bright = Find.named(body, "spotlight").areas[0]
        near(bright.y + bright.height, under("B" + last) + motion.size, "bright rows below the tools")
        var upper = Find.named(body, "heldAbove").area
        var lower = Find.named(body, "heldBelow").area
        near((upper.y + upper.height) * body.zoom, motion.at, "colour of the held cells ends at the tools")
        near(motion.toView(lower.y * body.zoom), motion.at + motion.size, "colour of the held cells goes on below the tools")
        near((lower.y + lower.height) * body.zoom, under("B" + last), "colour of the last held row")
        motion.reset()
        grid.contentY = 0
        var low = (motion.room - tools.fullHeight) / body.zoom
        var cell = "B" + file.rows(0, low, low)[0].name
        body.select(cell)
        motion.arrive()
        near(motion.at, under(cell), "gap below a cell near the lower edge")
        motion.reset()
        grid.contentY = 0
        body.select("B3")
        motion.arrive()
    }

    function drag(handle, x, y) {
        handle.finger = Qt.point(x, y)
        handle.movedTo(x, y)
    }

    function dragging() {
        var handle = Find.named(body, "endHandle")
        body.grab(true)
        var to = middle("C5")
        drag(handle, to.x, to.y)
        Find.same(body.block.name, "B3:C5", "cells after dragging the lower handle")
        Find.same(Find.named(body, "summary").cells, 6, "number of cells")
        handle = Find.named(body, "startHandle")
        body.grab(false)
        to = middle("B4")
        drag(handle, to.x, to.y)
        Find.same(body.block.name, "B4:C5", "cells after dragging the upper handle")
        near(handle.area.x, file.block(0, "B4", "B4").area.x, "left side of the selection")
        handle = Find.named(body, "endHandle")
        near(handle.area.x, file.block(0, "C5", "C5").area.x + file.block(0, "C5", "C5").area.width, "right side of the selection")
    }

    function pulling() {
        var grid = Find.named(body, "grid")
        var handle = Find.named(body, "endHandle")
        body.grab(true)
        var to = middle("C5")
        grid.contentY = 200
        drag(handle, to.x, 200 + 5)
        Find.same(body.pull < -0.8 && body.pull > -1, true, "way the sheet goes at its upper edge")
        drag(handle, to.x, 200 + grid.height - 5)
        Find.same(body.pull > 0.8 && body.pull < 1, true, "way the sheet goes at its lower edge")
        drag(handle, to.x, 200 + grid.height / 2)
        Find.same(body.pull + " " + body.pullAside, "0 0", "way the sheet goes in its middle")
        drag(handle, grid.contentX + 5, 200 + grid.height / 2)
        Find.same(body.pullAside < -0.8 && body.pullAside > -1, true, "way the sheet goes at its left edge")
        drag(handle, grid.contentX + grid.width - 5, 200 + grid.height / 2)
        Find.same(body.pullAside > 0.8 && body.pullAside < 1, true, "way the sheet goes at its right edge")
        drag(handle, grid.contentX + grid.width + 5, 200 + grid.height / 2)
        Find.same(body.pullAside, 1, "way the sheet goes for a finger past its right edge")
        drag(handle, grid.contentX + grid.width - Theme.itemSizeSmall / 2 - 1, 200 + grid.height / 2)
        Find.same(body.pullAside, 0, "way the sheet goes for a finger near its right edge")
        grid.contentY = 0
        drag(handle, -9, -9)
        Find.same(body.to, "A1", "cell for a finger left of and above the sheet")
        drag(handle, to.x, to.y)
        drag(handle, file.pageWidth(0) * body.zoom + 20, to.y)
        Find.same(body.block.name, "B4:C5", "cells for a finger beside the sheet")
        body.grab(false)
        Find.same(body.block.name, "B4:C5", "cells after taking the other end")
        body.pull = 0
        body.openTools()
    }

    function colouring() {
        Find.named(body, "tools").tool("colour", "#FFF0A6")
        Find.same(body.selecting, true, "selection after a colour")
        Find.same(body.blocked, false, "taps held back by a colour")
    }

    function choose(name) {
        Find.named(body, "open-more").clicked(null)
        Find.same(more.rows + " " + more.column, "2 B", "what the page More is told")
        Find.named(more, name).clicked(null)
        Find.same(more, null, "page More after a choice")
    }

    function making() {
        if (file.working)
            return false
        choose("bold")
        Find.same(body.selecting + " " + body.blocked, "true false", "selection after bold")
    }

    function widening() {
        if (file.working)
            return false
        Find.named(body, "open-more").clicked(null)
        Find.same(more.bold, true, "bold told to the page More")
        more.destroy()
        var tools = Find.named(body, "tools")
        var slider = Find.named(tools, "slider")
        plainWidth = body.block.area.width
        choose("columnWidth")
        Find.same(tools.open + " " + slider.value, "columnWidth 13.29", "slider at the width there is")
        slider.released(null)
        newWidth = slider.value
        Find.same(body.selecting + " " + body.blocked, "true false", "selection after a new width")
    }

    function narrowed() {
        if (file.working)
            return false
        var tools = Find.named(body, "tools")
        Find.same(body.block.columnWidth, newWidth, "width of the column")
        Find.same(body.block.area.width < plainWidth / 2, true, "column drawn narrower")
        var next = file.beside(0, body.block.first, 0, 1)
        var area = file.block(0, next, next).area
        var letter = label(Find.named(body, "letters"), next.replace(/[0-9]/g, ""))
        near(letter.middle, area.x + area.width / 2, "letter of the column after a narrower one")
        Find.same(tools.open, "columnWidth", "set in the gap after a new width")
        tools.tool("columnWidth", "999")
    }

    function refused() {
        if (file.working)
            return false
        Find.same(body.block.columnWidth, newWidth, "width after a refused one")
        Find.same(Find.named(body, "tools").open, "", "set in the gap after a refused width")
    }

    function inserting() {
        if (file.working)
            return false
        choose("insertRowsBelow")
        Find.same(body.blocked + " " + body.mode, "true ", "taps held back while rows move")
        tap("B3")
        Find.same(body.mode, "", "typing while rows move")
        hold("B3")
        Find.same(body.mode, "", "selection while rows move")
        inserted = body.blockedBy
        use("clear")
        file.answered(inserted - 1, "")
        Find.same(body.blocked, true, "taps held back after the answer to an older change")
    }

    function busy() {
        var sign = Find.named(body, "busy")
        if (bar.opacity > 0)
            return false
        Find.same(sign.running, false, "busy sign without work")
        body.late = true
        Find.same(sign.running, true, "busy sign after long work")
        Find.same(body.mode + clear(sign), "true", "busy sign in sight while taps are held back")
        near(sign.y + sign.height / 2, strip.y + strip.height / 2, "height of the busy sign beside undo")
        body.late = false
    }

    function undoing() {
        if (body.blocked || file.working)
            return false
        Find.same(file.lastStep, inserted, "changes sent while rows moved")
        Find.same(shows("C4").input + "|" + shows("C6").input, "298.4|", "cells above and in the new rows")
        Find.same(shows("B9").input, "18.75", "cell after two rows were put above it")
        Find.same(shows("B11").input, "=C3+B3", "formula moved down")
        motion.arrive()
        tap("B9")
        Find.same(field.text, "18.75", "number that moved into a cell typed in before")
        Find.same(Find.named(body, "tools").wanted, false, "tools of selected cells while typing")
        tap("B3")
        Find.named(strip, "undo").clicked(null)
        Find.same(body.blocked, true, "taps held back by undo")
    }

    function leaving() {
        if (body.blocked)
            return false
        Find.same(shows("B9").input, "=C3+B3", "formula after undo")
        Find.same(file.canRedo, true, "redo after undo")
        var redo = Find.named(strip, "redo")
        tap("B3")
        Find.same(redo.enabled, true, "redo while nothing is typed")
        pad.key("1")
        Find.same(redo.enabled, false, "redo while a typed number would end it")
        field.cancelled()
    }

    function copying() {
        ownCopy.awake = true
        Clipboard.text = "older"
        hold("B4")
        use("copy")
        Find.same(ownCopy.step > 0, true, "copy on its way")
    }

    function cutting() {
        if (Clipboard.text === "older")
            return false
        Find.same(Clipboard.text.trim(), shows("B4").text, "copied cell")
        Clipboard.text = "older"
        body.drop()
        hold("B5")
        cutText = shows("B5").text
        use("cut")
        Find.same(body.selecting + " " + body.blocked, "true false", "selection after cutting")
    }

    function pasting() {
        if (Clipboard.text === "older" || file.working)
            return false
        Find.same(Clipboard.text.trim(), cutText, "cell on the clipboard after cutting")
        Clipboard.text = "77"
        body.drop()
        hold("B6")
        use("paste")
        Find.same(body.blocked + " " + body.mode, "true ", "taps held back while pasting")
    }

    function sorting() {
        if (body.blocked)
            return false
        Find.same(shows("B6").input, "77", "pasted cell")
        hold("B7")
        use("sortUp")
        Find.same(body.blocked, true, "taps held back while sorting")
    }

    function deletingRows() {
        if (body.blocked)
            return false
        hold("B7")
        use("deleteRows")
        Find.same(body.blocked, true, "taps held back while rows go")
    }

    function working() {
        if (body.blocked)
            return false
        body.patience = 1
        if (file.working)
            return Find.named(body, "busy").running
        heaped = Math.min(32000, 2 * heaped + 1000)
        file.changeArea(0, "N1", "paste", new Array(heaped).join("=SUM(A$1:C$200)\n"))
        return false
    }

    function workDone() {
        if (file.working)
            return false
        Find.same(Find.named(body, "busy").running, false, "busy sign once the work is done")
    }

    function summing() {
        if (body.blocked)
            return false
        hold("B3")
        body.to = "C3"
        file.changeCell(0, "B3", "11")
    }

    function summed() {
        if (file.working)
            return false
        Find.same(file.sum(0, "B3:C3").length > 0, true, "sum of two numbers")
        Find.same(Find.named(body, "summary").sum, file.sum(0, "B3:C3"), "sum after a change")
    }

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

    function otherSheet() {
        var grid = Find.named(body, "grid")
        body.drop()
        tap("B4")
        field.put("55", 2)
        grid.contentX = 40
        grid.contentY = 30
        body.show(1)
        Find.same(body.page + " " + body.mode + " " + field.editing, "1  false", "other sheet")
        Find.same(grid.contentX + " " + grid.contentY, "0 0", "place on the other sheet")
        body.type("A3")
        field.put("7", 1)
        body.accept()
        body.type("A3")
        Find.same(field.text, "7", "number typed on the other sheet before the document has it")
        body.drop()
    }

    function rowsSheet() {
        if (file.working)
            return false
        Find.same(shows("B4").input, "55", "number typed before another sheet was chosen")
        body.select("A100")
        body.to = "A300"
        motion.reset()
        Find.named(body, "grid").contentY = 0
        body.openTools()
        near(motion.at, file.block(1, "A100", "A100").area.y * body.zoom, "gap above a tall selection further down")
        body.drop()
        body.select("A3")
        use("clear")
        body.drop()
    }

    function locked() {
        if (file.working || lockedBody.document.status !== "ready")
            return false
        var area = file.block(1, "A3", "A3").area
        var x = area.x + area.width / 2
        var y = area.y + area.height / 2
        Find.same(file.place(1, x, y, x, y).input, "", "cell cleared on the other sheet")
        lockedBody.type("B3")
        Find.same(lockedBody.mode, "", "typing in a protected cell")
    }

    SheetBody {
        id: lockedBody

        width: 540
        height: 960
        document: Document {
            layoutWidth: 540
            path: Qt.resolvedUrl("../documents/budget.xlsx").toString().replace("file://", "")

            function isLocked(page, cell) {
                return cell === "B3"
            }
        }
    }
    Window {
        width: 540
        height: 960

        Loader {
            id: loader

            Component.onCompleted: setSource("../../qml/pages/DocumentPage.qml", {
                width: 540, height: 960, fileName: "budget.xlsx",
                path: Qt.resolvedUrl("../documents/budget.xlsx").toString().replace("file://", "")
            })
        }
    }
    TestEvent {
        id: finger
    }
    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: {
            if (!root.body || !root.field)
                return
            while (root.steps.length > 0 && root.steps[0]() !== false)
                root.steps = root.steps.slice(1)
            root.reachedEnd = root.steps.length === 0
        }
    }
}
