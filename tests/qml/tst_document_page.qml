// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/document"
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property bool turnedNote
    property var pageStack: ({ panelSize: 0 })
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property var files: ["budget.xlsx", "notes.pptx", "locked.docx", "notes.odt", "budget.ods", "talk.ppt", "damaged.pptx", "budget.xls"]
    readonly property var checks: [checkBudget, checkTalk, checkLocked, checkHidden, checkValues, checkOld, checkDamaged, checkMerged]
    property var waiting: [0, 1, 2, 3, 4, 5, 6, 7]

    function comesBack(body, page, x, y, what) {
        body.moveTo(page, x, y)
        var at = body.position()
        Find.same([at.page, Math.round(at.x), Math.round(at.y)].join(" "), [page, x, y].join(" "), what)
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

    function label(item, text) {
        var children = item.children
        for (var i = 0; i < children.length; ++i) {
            var found = children[i].text === text && children[i].visible ? children[i] : label(children[i], text)
            if (found)
                return found
        }
        return null
    }

    function textsIn(item) {
        var texts = item.middle === undefined ? 0 : 1
        for (var i = 0; i < item.children.length; ++i)
            texts += textsIn(item.children[i])
        return texts
    }

    function namesOf(item) {
        var names = item.line ? [item.text] : []
        for (var i = 0; i < item.children.length; ++i)
            names = names.concat(namesOf(item.children[i]))
        return names
    }

    function checkRowNames(body, grid, motion, numbers, what) {
        var names = namesOf(numbers)
        Find.same(names.filter(function(name, i) { return names.indexOf(name) !== i }).join(), "", "row numbers shown twice " + what)
        for (var y = 5; y < grid.height; y += grid.height / 5) {
            var place = grid.contentY + y
            if (motion.covers(place))
                continue
            var paper = motion.toPaper(place) / body.zoom
            var cell = body.document.place(body.page, 0, paper, 0, paper)
            if (!cell.name)
                continue
            var name = label(numbers, cell.name.slice(1))
            Find.same(!!name, true, "number of row " + cell.name + " " + what)
            var middle = cell.areas[0].y + cell.areas[0].height / 2
            near(name.mapToItem(grid, 0, name.height / 2).y, motion.toView(middle * body.zoom) - grid.contentY, "place of the number of row " + cell.name + " " + what)
        }
    }

    function checkBudget(page, body) {
        if (!Find.named(body, "sheets").height)
            return false
        Find.same(body.headHeight, body.headRoom, "room above a sheet that was just opened")
        comesBack(body, 1, 0, 300, "place on the second sheet")
        stretch(body, 2, 200, 100).ended()
        comesBack(body, 1, 0, 300, "place on a larger sheet")
        stretch(body, 0.5, 200, 100).ended()
        body.moveTo(0, 0, 1e6)
        var sheet = Find.named(body, "grid")
        Find.same(sheet.contentY, sheet.contentHeight - sheet.height, "scroll position past the end of a sheet")
        body.moveTo(0, 0, 0)
        sheet.contentX = 10
        Find.same(sheet.quickScroll, true, "fast scroll button of a sheet moved sideways")
        sheet.contentX = 0
        var gap = Find.named(body, "gap")
        var letters = Find.named(body, "letters")
        var numbers = Find.named(body, "numbers")
        if (numbers.filling || letters.filling)
            return false
        Find.same(body.title, "budget.xlsx", "title of the sheet")
        Find.same(numbers.width < page.width / 4, true, "row numbers leave room for the sheet")
        var x = label(letters, "B").middle * body.zoom
        var y = label(numbers, "3").middle * body.zoom
        body.hold(x, y)
        Find.same(body.selecting + " " + body.block.name, "true B3", "cell selected by holding it")
        Find.same(letters.current + numbers.current, "B3", "lit column and row")
        body.tap(x, y)
        Find.same(body.mode, "", "selection after a tap beside its tools")
        var sum = label(numbers, "8").middle * body.zoom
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
        checkRowNames(body, grid, motion, numbers, "below an open gap")
        grid.contentY = motion.at - 50
        checkRowNames(body, grid, motion, numbers, "above an open gap")
        motion.size = motion.fullSize
        checkLargerSheet(body, grid, motion, numbers)
        grid.locked = Flickable.VerticalFlick
        grid.movementEnded()
        Find.same(grid.locked, Flickable.HorizontalAndVerticalFlick, "ways to scroll after a swipe has ended")
        Find.named(body, "sheets").menu._contentColumn.children[1].clicked()
        Find.same(motion.moving, false, "gap moving after another sheet was chosen")
        Find.same(motion.reserved, 0, "room for the gap on another sheet")
        Find.same(grid.contentY, 0, "scroll position on another sheet")
        Find.same(body.page, 1, "chosen sheet")
        body.tap(label(letters, "B").middle * body.zoom, 5)
        Find.same(Find.named(body, "line").text, "Square", "heading on the second sheet")
        body.drop()
        checkManyRows(body, grid, motion, numbers)
        page.height = 2400
        checkRowNames(body, grid, motion, numbers, "in a taller page")
        page.height = 960
    }

    function checkManyRows(body, grid, motion, numbers) {
        motion.arrive()
        var made = textsIn(numbers)
        var fingers = stretch(body, 0.01, 100, 100)
        checkRowNames(body, grid, motion, numbers, "of many small rows")
        grid.contentY = grid.contentHeight / 2
        checkRowNames(body, grid, motion, numbers, "far down")
        fingers.moved(1, 100, 100)
        checkRowNames(body, grid, motion, numbers, "far down in the first size")
        Find.same(textsIn(numbers), made, "texts for row numbers after a pinch")
        fingers.ended()
        checkFarPinch(body, grid, motion, numbers)
    }

    function countAsked(names, find) {
        var asked = []
        names.linesBetween = function(from, to) {
            asked.push(from)
            return find(from, to)
        }
        return {
            twice: function() { return asked.filter(function(from, i) { return asked.indexOf(from) !== i }).join() },
            restart: function() { asked = [] },
            any: function() { return asked.length > 0 }
        }
    }

    function checkFarPinch(body, grid, motion, numbers) {
        grid.contentY = grid.contentHeight - 2 * grid.height
        var rows = countAsked(numbers, function(from, to) { return body.document.rows(body.page, from, to) })
        var fingers = stretch(body, 1.1, 100, 100)
        for (var by = 1.2; by < 2; by += 0.1)
            fingers.moved(by, 100, 100)
        fingers.ended()
        Find.same(rows.twice(), "", "row numbers far down worked out twice in one pinch")
        checkRowNames(body, grid, motion, numbers, "far down after a pinch")
        rows.restart()
        grid.contentY = 0
        Find.same(rows.any(), true, "row numbers worked out after a jump to the top")
    }

    function shownTimes(item, text) {
        var times = item.text === text && item.visible ? 1 : 0
        for (var i = 0; i < item.children.length; ++i)
            times += shownTimes(item.children[i], text)
        return times
    }

    function checkLettersWait(body, grid, fingers) {
        var letters = Find.named(body, "letters")
        var placed = 0
        var count = function() { ++placed }
        grid.contentX = 300
        letters.fromChanged.connect(count)
        fingers.moved(2.2, 200, 100)
        letters.fromChanged.disconnect(count)
        Find.same(placed, 1, "times the letters were placed in one step of a pinch")
    }

    function checkLetters(body, grid) {
        var letters = Find.named(body, "letters")
        var both = 0
        for (grid.contentX = 0; grid.contentX < 2000; grid.contentX += 45) {
            var from = grid.contentX / body.zoom
            var columns = body.document.columns(body.page, from + 0.01, from + grid.width / body.zoom - 0.01)
            both += columns.length > 1 ? 1 : 0
            columns.forEach(function(column) { checkWideLetter(letters, column, body.zoom, grid.contentX) })
        }
        Find.same(both > 0, true, "two wide columns in sight at once")
    }

    function checkWideLetter(letters, column, zoom, scrolled) {
        var start = column.start * zoom - scrolled
        var end = start + column.size * zoom
        var where = " of column " + column.name + " at " + scrolled
        var letter = label(letters, column.name)
        Find.same(shownTimes(letters, column.name), 1, "letters" + where)
        if (column.size * zoom < 0.6 * letters.width)
            return
        var x = letter.mapToItem(letters, 0, 0).x
        Find.same(x >= start - 1 && x + letter.width <= end + 1, true, "letter inside its column" + where)
        if (Math.min(end, letters.width) - Math.max(start, 0) < letter.width)
            return
        Find.same(x >= -1 && x + letter.width <= letters.width + 1, true, "letter in sight" + where)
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
        checkLetters(body, grid)
        checkLettersWait(body, grid, fingers)
        fingers.moved(100, numbers.width + 100, 100)
        checkLetters(body, grid)
        fingers.moved(0.01, numbers.width + 100, 100)
        near(body.zoom * 100, body.plainZoom * 40, "smallest sheet, in percent")
        checkRowNames(body, grid, motion, numbers, "of the smallest sheet")
        fingers.moved(1, numbers.width + 100, 100)
        fingers.ended()
        near(body.zoom, zoom, "sheet zoom taken back")
    }

    function checkTalk(page, body) {
        Find.same(!!Find.named(body, "save"), true, "Save in the menu of slides")
        Find.same(body.count, 5, "slides in the list")
        Find.same(Find.named(body, "flick").contentY, 0, "place of slides opened for the first time")
        Find.same(Find.named(body, "header").description, "5 slides", "slides in the header")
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
        checkSlidePlaces(page, body, flick)
        checkTurned(page, body, flick)
        checkPassing(page, body, flick)
    }

    function checkSlidePlaces(page, body, flick) {
        page.height = 480
        comesBack(body, 1, 0, 20, "place just under the top of a slide")
        comesBack(body, 1, 0, -30, "place just above a slide")
        body.moveTo(body.count - 1, 0, 200)
        var end = flick.contentY
        Find.same(Math.round(end), Math.round(flick.contentHeight - flick.height), "scroll position past the last slide")
        var at = body.position()
        body.moveTo(0, 0, 0)
        Find.same(flick.contentY, 0, "scroll position at the first slide")
        body.moveTo(at.page, at.x, at.y)
        Find.same(Math.round(flick.contentY), Math.round(end), "scroll position back at the last slide")
        stretch(body, 3, 100, 100).ended()
        comesBack(body, 1, 0, 20, "place on a larger slide")
        stretch(body, 0.1, 100, 100).ended()
        page.height = 960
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
        body.tallest = 100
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
        Find.same(page.problem("lost"), "The changes since you last saved are lost", "words about lost changes")
        Find.same(page.hint("lost").indexOf("The file is as you last saved it."), 0, "words about the file after changes were lost")
        page.saveAndLeave()
        Find.same(Find.named(page, "saving").leaving, true, "leaving a page that shows no document")
    }

    function openGap(place, view) {
        gap.reset()
        gap.lift = 0
        gap.room = 500
        gap.paperHeight = 2000
        gap.fullSize = 100
        scroller.contentY = view
        gap.openAt(place)
        gap.arrive()
    }

    function closeGap(keepBelow) {
        gap.close(keepBelow)
        gap.arrive()
        Find.same(gap.size + " " + gap.reserved, "0 0", "height of a closed gap")
        return scroller.contentY
    }

    function checkGapInSight() {
        openGap(300, 40)
        Find.same(gap.at + " " + gap.size + " " + scroller.contentY, "300 100 40", "gap opened in sight")
        openGap(450, 0)
        Find.same(scroller.contentY, 50 + Theme.paddingLarge, "place that shows a gap near the lower edge")
        scroller.contentY = 0
        gap.keepInSight()
        Find.same(scroller.contentY, 50 + Theme.paddingLarge, "place that shows the gap again")
        scroller.contentY = 200
        gap.lift = 30
        gap.keepInSight()
        gap.keepInSight()
        Find.same(scroller.contentY, 200, "place of a gap in sight while the head grows")
        closeGap()
        scroller.contentY = 0
        gap.keepInSight()
        Find.same(scroller.contentY, 0, "place without a gap")
        gap.openAt(450)
        gap.keepInSight()
        Find.same(gap.moving + " " + scroller.contentY, "true 0", "place while the gap is on its way")
        gap.arrive()
        openGap(300, 40)
        closeGap()
        gap.lift = 30
        gap.openAt(300)
        gap.arrive()
        Find.same(scroller.contentY, 70, "place under a head that grows")
        openGap(300, 20)
        closeGap()
        gap.lift = -80
        gap.openAt(300)
        gap.arrive()
        Find.same(scroller.contentY, 0, "place under a head that shrinks")
    }

    function checkGapFollows() {
        openGap(300, 50)
        gap.follow(350, 250)
        Find.same(gap.moving + " " + gap.at + " " + scroller.contentY, "false 350 100", "gap at the next row")
        gap.follow(280, 1000)
        Find.same(gap.at + " " + scroller.contentY, "280 30", "gap at an earlier row")
        openGap(60, 0)
        gap.follow(120, 0)
        Find.same(gap.at + " " + scroller.contentY, "120 0", "first row in sight after the gap went to the next")
        openGap(300, 250)
        gap.follow(500, undefined, true)
        Find.same(gap.at + " " + scroller.contentY, "500 150", "place that leaves a tapped row below the gap where it was")
        gap.follow(400)
        Find.same(gap.at + " " + scroller.contentY, "400 150", "place that leaves a tapped row above the gap where it was")
        openGap(450, 0)
        scroller.contentY = 0
        gap.follow(460)
        Find.same(scroller.contentY, 60 + Theme.paddingLarge, "place that shows the followed gap")
        openGap(300, 0)
        gap.follow(551)
        Find.same(gap.moving + " " + gap.open + " " + gap.at, "true false 300", "gap that closes before it opens far away")
        gap.arrive()
        Find.same(gap.open + " " + gap.at, "true 551", "gap opened far away")
        gap.reset()
        gap.openAt(300)
        gap.follow(310)
        Find.same(gap.moving + " " + gap.at + " " + gap.size, "false 310 100", "gap that followed on its way open")
    }

    function checkGapShut() {
        openGap(300, 100)
        Find.same(closeGap(), 100, "place after a gap below the view's edge closed")
        openGap(300, 0)
        scroller.contentY = 350
        Find.same(closeGap(), 300, "place after a gap half above the view closed")
        openGap(300, 0)
        scroller.contentY = 600
        Find.same(closeGap(), 500, "place after a gap above the view closed")
        openGap(300, 0)
        scroller.contentY = 350
        Find.same(closeGap(true), 250, "place that keeps what is below the gap")
        openGap(300, 100)
        gap.lift = 30
        Find.same(closeGap(), 130, "place after the gap closed under a head that grows")
        openGap(300, 0)
        gap.lift = 30
        Find.same(closeGap(), 0, "top of the paper under a head that grows")
        openGap(600, 300)
        gap.paperHeight = 700
        gap.room = 400
        Find.same(closeGap(), 200, "last place on the paper")
        openGap(600, 300)
        gap.paperHeight = 700
        gap.room = 400
        gap.lift = 30
        Find.same(closeGap(), 300, "last place under a head that grows")
        openGap(300, 10)
        gap.lift = -80
        Find.same(closeGap(), 0, "first place on the paper")
    }

    function checkGapGrows() {
        openGap(450, 0)
        gap.fullSize = 200
        Find.same(gap.reserved, 200, "room for a gap that grows")
        gap.arrive()
        Find.same(gap.size + " " + scroller.contentY, "200 " + (150 + Theme.paddingLarge), "gap that grew in sight")
        gap.reset()
        gap.fullSize = 100
        scroller.contentY = 40
        gap.lift = 30
        gap.openAt(300)
        gap.lift = 0
        gap.fullSize = 110
        gap.arrive()
        Find.same(gap.size + " " + scroller.contentY, "110 70", "place after a gap grew on its way open under a head that moves")
        closeGap()
        gap.fullSize = 300
        Find.same(gap.moving + " " + gap.reserved, "false 0", "closed gap after its tools grew")
    }

    function checkHidden(page, body) {
        var note = Find.named(body, "note")
        Find.same(note.text, "Comments, headers and footers of this file are not shown", "note on a text")
        Find.same(note.height > note.implicitHeight, true, "room for the note")
        var end = note.mapToItem(body, 0, note.height).y
        Find.same(Find.named(body, "touch").mapToItem(body, 0, 0).y, end, "text starts below the note")
        Find.same(Find.named(body, "paper").mapToItem(body, 0, 0).y, end, "drawing starts below the note")
    }

    function tapCell(body, name) {
        var area = body.areaOf(name, body.revision)
        var motion = Find.named(body, "motion")
        motion.arrive()
        body.tap((area.x + area.width / 2) * body.zoom, motion.toView((area.y + area.height / 2) * body.zoom))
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
        body.moveTo(0, 0, 0)
        tapCell(body, "B3")
        Find.same(body.mode, "selecting", "tap on a cell that can't be changed")
        Find.same(Find.named(body, "gapPlace").text + " " + Find.named(body, "gapContent").text, "B3 820", "what a cell that can't be changed holds")
        Find.same(Find.named(body, "title").visible, false, "cell named only once")
        Find.same(Notices._currentNotice.text, "Only xlsx files can be edited", "words about a sheet that can't be changed")
        Find.same(Find.named(body, "other").text, "", "adding and renaming sheets in a sheet that can't be changed")
        Notices.show("before another tap")
        tapCell(body, "B4")
        Find.same(Find.named(body, "gapPlace").text, "B4", "cell after another tap")
        Find.same(Notices._currentNotice.text, "before another tap", "notice after another tap")
        body.to = "B5"
        Find.same(Find.named(body, "gapPlace").text + Find.named(body, "gapContent").text, "B4 to B5", "several cells that can't be changed")
        body.to = "B4"
        tapCell(body, "B4")
        Find.same(body.mode, "", "second tap on the same cell")
        body.hold(10, 10)
        Find.same(Find.named(body, "tools").fixed + " " + !!Find.named(body, "copy"), "true true", "tools in a sheet that can't be changed")
    }

    function checkMerged(page, body) {
        tapCell(body, "A1")
        Find.same(Find.named(body, "gapPlace").text + ": " + Find.named(body, "gapContent").text, "A1 to D1: " + body.document.place(0, 5, 5, 5, 5).input, "what a merged cell that can't be changed holds")
        Find.same(Find.named(body, "gapContent").text !== "", true, "text of a merged cell")
        Find.same(Find.named(body, "strip").shown, false, "undo in a sheet that can't be changed")
    }

    function checkOld(page, body) {
        Find.same(body.count, 2, "slides of an old presentation")
        var note = Find.named(body, "note")
        Find.same(note.text + note.height, "0", "note on slides that are shown whole")
    }

    function checkDamaged(page, body) {
        if (turnedNote) {
            if (!Find.named(body, "strip").shown)
                return false
            Find.same(Find.named(body, "header").beside, false, "note beside the title when Undo stands there")
            return true
        }
        turnedNote = true
        var note = Find.named(body, "note")
        Find.same(note.text, "Some parts of this file can't be shown", "note on slides")
        Find.same(note.height > note.implicitHeight, true, "room for a note on slides")
        body.turned = true
        Find.same(Find.named(body, "header").beside, true, "note beside the title on a turned phone")
        body.hold(100, 100)
        body.document.changeSlide("hide", "")
        return false
    }

    function look() {
        waiting = waiting.filter(function(number) {
            var page = pages.itemAt(number).item
            if (!page || !page.ready && !page.failed)
                return true
            return checks[number](page, Find.named(page, "body").item) === false
        })
        reachedEnd = waiting.length === 0
    }

    Component.onCompleted: {
        checkGapInSight()
        checkGapFollows()
        checkGapShut()
        checkGapGrows()
    }

    Item {
        id: scroller

        property real contentY

        height: 500
    }
    GapMotion {
        id: gap

        flick: scroller
        zoom: 2
    }
    Repeater {
        id: pages

        model: root.files

        Loader {
            Component.onCompleted: setSource("../../qml/pages/DocumentPage.qml", {
                visible: true, width: 540, height: 960, path: root.folder + modelData, fileName: modelData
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
