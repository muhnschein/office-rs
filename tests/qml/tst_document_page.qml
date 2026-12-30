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
    readonly property var files: ["letter.docx", "budget.xlsx", "talk.pptx", "locked.docx", "notes.docx", "notes.odt", "budget.ods", "talk.ppt", "damaged.pptx"]
    readonly property var checks: ({ places: checkPlaces, letter: checkLetter, larger: checkLargerText, turned: checkTurnedText, largest: checkLargestText, budget: checkBudget, talk: checkTalk, locked: checkLocked, notes: checkNotes, largerNotes: checkLargerNotes, hidden: checkHidden, values: checkValues, old: checkOld, damaged: checkDamaged })
    readonly property var pageOf: ({ places: 0, letter: 0, larger: 0, turned: 0, largest: 0, budget: 1, talk: 2, locked: 3, notes: 4, largerNotes: 4, hidden: 5, values: 6, old: 7, damaged: 8 })
    property var seen: ({})
    property var waiting: ["places", "letter", "larger", "turned", "largest", "budget", "talk", "locked", "notes", "largerNotes", "hidden", "values", "old", "damaged"]

    function comesBack(body, page, x, y, what) {
        body.moveTo(page, x, y)
        var at = body.position()
        Find.same([at.page, Math.round(at.x), Math.round(at.y)].join(" "), [page, x, y].join(" "), what)
    }

    function checkPlaces(page, body) {
        if (!turned) {
            var flick = Find.named(body, "flick")
            comesBack(body, 0, 0, 100, "place in a letter")
            body.moveTo(0, 0, 1e6)
            Find.same(Math.round(flick.contentY), Math.round(flick.contentHeight - flick.height), "scroll position past the end of a letter")
            comesBack(body, 0, 0, 0, "start of a letter")
            Find.same(flick.contentY, 0, "scroll position at the start of a letter")
            turned = { step: 0, zoom: body.zoom }
            holdLine(body, 400)
            turn(page, body, 960, 540)
            return false
        }
        if (body.stretching || !body.arrived())
            return false
        if (turned.step === 8) {
            body.moveTo(0, 0, 0)
            Find.named(body, "view").whole(body.revision)
            turned = null
            return true
        }
        var y = body.position().y
        var steps = ["turning", "turning back", "a pinch in the middle of turning", "scrolling and turning back",
            "a turn and a swipe", "turning back in the lower half", "a pinch and a turn at once", "turning back at the end"]
        var slack = [2, 6, 7].indexOf(turned.step) < 0 ? 0 : 20
        var ends = [textTo(body, 0, y + 1 - slack), textTo(body, 1000, y + 1 + slack)]
        Find.same(ends[0] <= turned.letters && turned.letters <= ends[1], true, "letter " + turned.letters + " on top after " + steps[turned.step] + ", in " + ends.join(" to "))
        var header = Find.named(body, "header").height
        var paper = Math.ceil(body.document.pageHeight(0) * body.zoom)
        Find.same(Find.named(body, "flick").contentHeight, header + paper, "height to scroll after " + steps[turned.step])
        if (turned.step === 0) {
            turn(page, body, 540, 960)
        } else if (turned.step === 1) {
            turn(page, body, 960, 540)
            stretch(body, 1.2, 100, 200).ended()
            stretch(body, 1 / 1.2, 100, 200).ended()
        } else if (turned.step === 2) {
            holdLine(body, 600)
            turn(page, body, 540, 960)
            body.wrapped(body.pageWidth + 10)
            Find.same(body.stretching, false, "page stretched by news of a width no longer asked for")
        } else {
            checkLower(page, body)
        }
        ++turned.step
        return false
    }

    function checkLower(page, body) {
        var flick = Find.named(body, "flick")
        if (turned.step === 3) {
            page.textZoom = turned.zoom
            turn(page, body, 960, 540)
            flick.contentY += 300
            body.scrolled()
            noteTop(body)
        } else if (turned.step === 4) {
            holdLine(body, 0.8 * body.document.pageHeight(0))
            var y = body.position().y
            turn(page, body, 540, 960)
            Find.same(body.position().y, y, "place on the page before turning while it is still shown")
        } else if (turned.step === 5) {
            holdLine(body, 600)
            stretch(body, 1.2, 100, 900).ended()
            Find.same(body.stretching, true, "page stretched when the phone turns")
            turn(page, body, 960, 540)
        } else if (turned.step === 6) {
            body.moveTo(0, 0, 1e6)
            turn(page, body, 540, 960)
        } else {
            page.textZoom = 100
            near(body.zoom, page.width / body.leastPageWidth, "zoom of text as large as it gets")
            page.textZoom = turned.zoom
        }
    }

    function noteTop(body) {
        turned.letters = textTo(body, body.pageWidth / 2, body.position().y + 1)
    }

    function textTo(body, x, y) {
        return body.document.place(0, 40, 40, x, y).text.length
    }

    function holdLine(body, from) {
        var held = {}
        for (var y = from; !held.areas; y += 5)
            held = body.document.place(0, 106, y, 106, y)
        body.moveTo(0, 0, held.areas[0].y + 1)
    }

    function turn(page, body, width, height) {
        noteTop(body)
        page.orientationTransitionRunning = true
        page.height = height
        page.width = width
        page.orientationTransitionRunning = false
    }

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
        var gap = Find.named(body, "gap")
        var motion = Find.named(body, "motion")
        if (seen.zoom === undefined) {
            motion.reset()
            flick.contentY = 400 * body.zoom
            body.hold(60 * body.zoom, 440 * body.zoom)
            seen = { zoom: body.zoom, word: gap.copied, y: flick.contentY }
            Find.same(gap.copied.length > 0, true, "word held before the pinch")
            var fingers = stretch(body, 1.4, 100, 200)
            near(body.zoom / seen.zoom * 100, 140, "text size while two fingers are down, in percent")
            Find.same(page.backNavigation, false, "back swipe during a pinch")
            Find.same(flick.interactive, false, "scrolling during a pinch")
            seen.place = body.firstMark.y * body.zoom - flick.contentY
            seen.gapPlace = motion.at - flick.contentY
            fingers.ended()
            Find.same(body.stretching, true, "large page shown until the text is wrapped anew")
            return false
        }
        if (body.stretching)
            return false
        checkWaiting(body, motion)
        near(body.zoom / seen.zoom * 100, 140, "text size after the pinch, in percent")
        near(body.pageWidth * body.zoom, page.width, "width of the text wrapped anew")
        Find.same(flick.contentX, 0, "sideways place after the pinch")
        Find.same(gap.copied, seen.word, "word held after the pinch")
        near(motion.at, (body.lastMark.y + body.lastMark.height) * body.zoom + Theme.paddingSmall, "gap below the held word")
        Find.same(Math.abs(body.firstMark.y * body.zoom - flick.contentY - seen.place) < 40 * body.zoom, true, "held word stays near its place on screen")
        Find.same(page.backNavigation, true, "back swipe after the pinch")
        checkGrip(body, motion, Find.named(body, "endHandle"))
        return true
    }

    function checkWaiting(body, motion) {
        var handle = Find.named(body, "endHandle")
        var gap = Find.named(body, "gap")
        var view = Find.named(body, "view")
        near(gap.y - Find.named(body, "flick").contentY, seen.gapPlace, "gap on screen while the old picture is shown")
        Find.same(handle.opacity, 0, "handle on the old picture")
        Find.same(motion.moving, false, "gap moving on the old picture")
        body.tap(1)
        body.hold(60 * body.zoom, 20 * body.zoom)
        Find.same(gap.copied, seen.word, "word held after a tap and a hold on the old picture")
        view.whole(body.revision - 1)
        Find.same(handle.opacity, 0, "handle after late news of an older picture")
        view.whole(body.revision)
        Find.same(handle.opacity, 1, "handle once the new picture is there")
        near(gap.y, motion.at, "gap once the new picture is there")
    }

    function checkGrip(body, motion, handle) {
        motion.arrive()
        Find.same(motion.open, true, "gap open before a finger is on the handle")
        var gap = Find.named(body, "gap")
        var words = gap.copied
        var x = body.lastMark.x * body.zoom
        var y = body.lastMark.y * body.zoom
        handle.press(x, y)
        handle.move(x + Theme.startDragDistance - 1, y + Theme.startDragDistance - 1)
        Find.same(motion.open, true, "gap open while a finger rests on the handle")
        Find.same(gap.copied, words, "words held while a finger rests on the handle")
        handle.move(x + Theme.startDragDistance, y)
        Find.same(handle.dragged, true, "handle dragged sideways")
        handle.press(x, y)
        handle.move(x, y + Theme.startDragDistance)
        Find.same(handle.dragged, true, "handle dragged down")
        Find.same(motion.open, false, "gap open while the handle is dragged")
        Find.same(gap.copied !== words, true, "other words held after dragging the handle")
        motion.arrive()
        body.waiting = true
        handle.dragged = false
        body.placeGap()
        Find.same(motion.open, false, "gap opened on the old picture")
        body.waiting = false
        motion.arrive()
        Find.same(motion.open, true, "gap open again on the new picture")
    }

    function checkTurnedText(page, body) {
        var flick = Find.named(body, "flick")
        var gap = Find.named(body, "gap")
        var view = Find.named(body, "view")
        if (seen.revision === undefined) {
            seen.revision = body.revision
            seen.gapPlace = gap.y - flick.contentY
            page.width = 700
            return false
        }
        if (body.revision === seen.revision)
            return false
        if (page.width === 700) {
            Find.same(body.waiting, true, "marks wait after the page became wider")
            near(gap.y - flick.contentY, seen.gapPlace, "gap on screen while the page before turning is shown")
            view.whole(body.revision)
            Find.same(body.waiting, false, "marks wait once the wider page is there")
            seen.revision = body.revision
            page.width = 540
            return false
        }
        view.whole(body.revision)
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
        near(body.gapPlace() * 10, ((body.lastMark.y + body.lastMark.height) * body.zoom + Theme.paddingSmall * 0.7) * 10, "gap close below smaller text, in tenths")
        var pinch = Find.named(body, "pinch")
        var place = pinch.toContent(pinch.held).y - pinch.seenAt
        near(flick.contentY, Math.min(place, flick.contentHeight - flick.height), "place of the held line in smaller text")
        body.scrollTo(1e9)
        near(flick.contentY, flick.contentHeight - flick.height, "farthest place in the text")
        return true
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
        comesBack(body, 1, 0, 300, "place on the second sheet")
        stretch(body, 2, 200, 100).ended()
        comesBack(body, 1, 0, 300, "place on a larger sheet")
        stretch(body, 0.5, 200, 100).ended()
        body.moveTo(0, 0, 1e6)
        var sheet = Find.named(body, "grid")
        Find.same(sheet.contentY, sheet.contentHeight - sheet.height, "scroll position past the end of a sheet")
        body.moveTo(0, 0, 0)
        var fast = sheet.quickScroll
        sheet.contentX = 10
        Find.same(sheet.quickScroll, fast, "fast scroll button of a sheet moved sideways")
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
        Find.same(gap.place, "B3", "cell named in the gap")
        Find.same(gap.content, "820", "what the cell holds")
        Find.same(gap.copied, "820.00 €", "what the cell shows")
        Find.same(letters.current + numbers.current, "B3", "lit column and row")
        var sum = label(numbers, "8").middle * body.zoom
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
        motion.size = 2 * numbers.chunk * numbers.zoom
        grid.contentY = motion.at + motion.size + 5
        checkRowNames(body, grid, motion, numbers, "below an open gap")
        grid.contentY = motion.at - 50
        checkRowNames(body, grid, motion, numbers, "above an open gap")
        checkLargerSheet(body, grid, motion, numbers)
        grid.locked = Flickable.VerticalFlick
        grid.movementEnded()
        Find.same(grid.locked, Flickable.HorizontalAndVerticalFlick, "ways to scroll after a swipe has ended")
        Find.named(body, "sheets").currentIndex = 1
        Find.same(motion.moving, false, "gap moving after another sheet was chosen")
        Find.same(motion.reserved, 0, "room for the gap on another sheet")
        Find.same(grid.contentY, 0, "scroll position on another sheet")
        Find.same(body.page, 1, "chosen sheet")
        body.hold(label(letters, "B").middle * body.zoom, 5)
        Find.same(gap.content, "Square", "heading on the second sheet")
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
        Find.same(body.count, 3, "slides in the list")
        Find.same(Find.named(body, "flick").contentY, 0, "place of slides opened for the first time")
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
        checkSlidePlaces(page, body, flick)
        checkTurned(page, body, flick)
        checkPassing(page, body, flick)
    }

    function checkSlidePlaces(page, body, flick) {
        page.height = 480
        comesBack(body, 1, 0, 20, "place just under the top of a slide")
        comesBack(body, 1, 0, -30, "place just above a slide")
        body.moveTo(2, 0, 200)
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

    function checkNotes(page, body) {
        var gap = Find.named(body, "gap")
        var bottom = body.document.pageHeight(0) - 44
        body.hold(120 * body.zoom, bottom * body.zoom)
        Find.named(body, "endHandle").movedTo(20 * body.zoom, 40 * body.zoom)
        Find.same(gap.copied.indexOf("Its lamp") >= 0 && gap.copied.indexOf("\n") < 0, true, "last note reached from its middle")
        body.drop()
        checkKept(body, "endHandle", [40, 40], [120, bottom])
        checkKept(body, "startHandle", [120, bottom], [20, 40])
    }

    function checkKept(body, name, held, other) {
        var gap = Find.named(body, "gap")
        var handle = Find.named(body, name)
        body.hold(held[0] * body.zoom, held[1] * body.zoom)
        var word = gap.copied
        Find.same(word.length > 0, true, "word held before " + name + " leaves its text")
        handle.grabbed()
        handle.movedTo(other[0] * body.zoom, other[1] * body.zoom)
        Find.same(gap.copied.length > word.length, true, "passage grows after " + name + " left its text")
        var kept = handle.above ? gap.copied.slice(-word.length) : gap.copied.slice(0, word.length)
        Find.same(kept, word, "held word after " + name + " left its text")
        var passage = gap.copied
        Find.named(body, handle.above ? "endHandle" : "startHandle").grabbed()
        Find.same(gap.copied, passage, "passage after the handle opposite " + name + " was grabbed")
        body.drop()
    }

    function checkLargerNotes(page, body) {
        var gap = Find.named(body, "gap")
        if (seen.sizes === undefined)
            seen.sizes = [1.4, 0.7]
        var size = seen.sizes[0]
        if (seen.kept === undefined) {
            var text = [60, 40]
            var note = [90, body.document.pageHeight(0) - 44]
            var held = size > 1 ? text : note
            var other = size > 1 ? note : text
            var handle = Find.named(body, size > 1 ? "endHandle" : "startHandle")
            body.hold(held[0] * body.zoom, held[1] * body.zoom)
            var word = gap.copied
            handle.grabbed()
            handle.movedTo(other[0] * body.zoom, other[1] * body.zoom)
            Find.same(gap.copied.length > word.length, true, "passage grows before the pinch to " + size)
            seen.kept = gap.copied
            seen.noteZoom = body.zoom
            stretch(body, size, 100, 200).ended()
        }
        if (body.stretching || !body.arrived())
            return false
        Find.named(body, "view").whole(body.revision)
        near(body.zoom / seen.noteZoom * 100, size * 100, "text size after the pinch over notes, in percent")
        Find.same(gap.copied, seen.kept, "passage after the pinch to " + size)
        body.drop()
        Find.named(body, "motion").reset()
        seen.kept = undefined
        seen.sizes.shift()
        return seen.sizes.length === 0
    }

    function checkHidden(page, body) {
        var note = Find.named(body, "note")
        Find.same(note.text, "Comments, headers and footers of this file are not shown", "note on a text")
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
        var note = Find.named(body, "note")
        Find.same(note.text + note.height, "0", "note on slides that are shown whole")
    }

    function checkDamaged(page, body) {
        var note = Find.named(body, "note")
        Find.same(note.text, "Some parts of this file can't be shown", "note on slides")
        Find.same(note.height > note.implicitHeight, true, "room for a note on slides")
    }

    function look() {
        waiting = waiting.filter(function(name) {
            var page = pages.itemAt(pageOf[name]).item
            if (!page || !page.ready && !page.failed)
                return true
            if (waiting.indexOf(name) > 0 && pageOf[name] === pageOf[waiting[waiting.indexOf(name) - 1]])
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
