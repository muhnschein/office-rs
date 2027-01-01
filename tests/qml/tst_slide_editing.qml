// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int done
    property int stepBefore
    property int revisionBefore
    property real viewBefore
    property Item viewerBefore
    property bool backInFront
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property Item current: pageStack.currentPage
    property Item page
    property Item body
    property Item flick
    property Item motion
    property Item tools
    property QtObject file
    readonly property var title: ({ x: 85, y: 100 })
    readonly property var line: ({ x: 85, y: 200 })
    readonly property var nowhere: ({ x: 930, y: 20 })
    readonly property var steps: [
        { until: opened, check: tapShowsTheSlide },
        { until: slideShown, check: goBack },
        { until: backOnPage, check: holdWord },
        { until: gapOpen, check: wordHeld },
        { until: gapOpen, check: boldPressed },
        { until: answered, check: allStayBright },
        { until: gapOpen, check: holdBelowTheGap },
        { until: answered, check: slideStaysUnderTheFinger },
        { until: gapOpen, check: lowerSlideHeld },
        { until: gapOpen, check: stretchToTheLineBelow },
        { until: gapOpen, check: stretched },
        { until: gapOpen, check: pullTheStart },
        { until: gapOpen, check: cutTheWord },
        { until: typing, check: wordIsCut },
        { until: gapOpen, check: pasteOverTheWord },
        { until: typing, check: wordIsPasted },
        { until: answered, check: cutAndPasteUndone },
        { until: gapOpen, check: startPulled },
        { until: typing, check: caretBehindTheWord },
        { until: typing, check: titleTapped },
        { until: left, check: holdAgain },
        { until: gapOpen, check: typeAgain },
        { until: typing, check: tapBesideTheText },
        { until: left, check: slideLeft },
        { until: left, check: nothingShown },
        { until: gapOpen, check: tapBesideClosesTheGap },
        { until: left, check: holdEmptyPlace },
        { until: gapOpen, check: toolsWithoutText },
        { until: moreShown, check: moreWithoutText },
        { until: typing, check: newSlideAsksForItsTitle },
        { until: typing, check: titleIsTyped },
        { until: typing, check: bodyIsTapped },
        { until: gapOpen, check: keyboardSwipedAway },
        { until: typing, check: tapBesideTheCaret },
        { until: typing, check: toolsByTheCaretHandle },
        { until: gapOpen, check: openMore },
        { until: moreShown, check: moreWithText },
        { until: placesShown, check: pickLastPlace },
        { until: gapAgain, check: slideMoved },
        { until: moreShown, check: hide },
        { until: gapAgain, check: slideHidden },
        { until: moreShown, check: remove },
        { until: leftAgain, check: slideDeleted },
        { until: answered, check: slideIsBack },
        { until: gapOpen, check: openBackground },
        { until: colorsShown, check: pickColor },
        { until: gapAgain, check: colorShown },
        { until: gapOpen, check: wider },
        { until: gapOpen, check: gapFollowsTheSlides },
        { until: opening, check: turnWithAWordHeld },
        { until: viewMoved, check: toolsAndWordInSight },
        { until: gapOpen, check: movedSlideInSight },
        { until: left, check: slideStaysCut }
    ]

    function answered() {
        return file.lastStep > stepBefore && !file.moving && !motion.moving
    }

    function send(act) {
        stepBefore = file.lastStep
        act()
    }

    function gapOpen() {
        return answered() && motion.open
    }

    function gapAgain() {
        return backOnPage() && gapOpen()
    }

    function typing() {
        return answered() && body.writing && current === page && !pageStack.busy
    }

    function left() {
        return answered() && body.held < 0 && !motion.open && motion.reserved === 0
    }

    function leftAgain() {
        return backOnPage() && left()
    }

    function backOnPage() {
        return current === page && !pageStack.busy
    }

    function place(slide, spot) {
        return Qt.point(spot.x * body.zoom, body.top(slide) + spot.y * body.zoom)
    }

    function tap(slide, spot) {
        var at = place(slide, spot)
        var touch = Find.named(body, "touch")
        touch.press(at.x, at.y)
        touch.release(at.x, at.y)
    }

    function hold(slide, spot) {
        var at = place(slide, spot)
        var touch = Find.named(body, "touch")
        touch.press(at.x, at.y)
        touch.hold(at.x, at.y)
        return touch
    }

    function holdAndLetGo(slide, spot) {
        send(function() { hold(slide, spot).leave() })
    }

    function press(name) {
        Find.named(tools, name).clicked(null)
    }

    function named(name) {
        return Find.named(body, name)
    }

    function near(found, wanted, what) {
        Find.same(Math.abs(found - wanted) <= 1, true, what + " (" + found + ", expected " + wanted + ")")
    }

    function gapUnder(slide, what) {
        Find.same(body.held, slide, "held slide " + what)
        near(motion.at, (slide + 1) * body.step, "gap below the held slide " + what)
    }

    function opened() {
        var found = current ? Find.named(current, "body") : null
        if (!found || !found.item || found.item.count !== 5 || pageStack.busy)
            return false
        page = current
        body = found.item
        flick = named("flick")
        motion = named("motion")
        tools = named("tools")
        file = body.document
        return true
    }

    function tapShowsTheSlide() {
        Find.same(named("hint").shown, true, "hint on the first deck")
        Find.same(named("strip").shown, false, "undo strip on an untouched deck")
        Find.same(named("heldSlide").visible, false, "frame around an untouched slide")
        tap(1, line)
    }

    function slideShown() {
        return current !== page && current.current === 1 && !pageStack.busy
    }

    function goBack() {
        Find.same(named("hint").shown, false, "hint after a slide was tapped")
        pageStack.pop(page, PageStackAction.Immediate)
    }

    function holdWord() {
        Find.same(file.lastStep, 0, "steps asked for by a tap")
        flick.contentY = 0
        send(function() {
            var touch = hold(1, line)
            Find.same(page.backNavigation, false, "back swipe while a finger holds a word")
            touch.leave()
        })
    }

    function placeInTheGap() {
        var before = flick.contentY
        flick.contentY = body.top(body.held + 1) - 20
        var at = body.position()
        Find.same(at.page + " " + Math.round(at.y), (body.held + 1) + " 0", "place to remember while the tools are on top")
        flick.contentY = before
    }

    function wordHeld() {
        placeInTheGap()
        Find.same(file.selectedText(), "Built", "held word")
        gapUnder(1, "after a hold")
        Find.same(motion.size, motion.fullSize, "height of the open gap")
        near(motion.fullSize, 3 * Theme.itemSizeSmall, "height of the tools")
        near(body.top(2), 2 * body.step + motion.size, "place of the next slide")
        near(body.top(1), body.step, "place of the held slide")
        var frame = named("frame")
        near(frame.x, 64.8 * body.zoom, "left of the frame")
        near(frame.height, 324 * body.zoom, "height of the frame")
        near(named("heldSlide").y, body.step, "place of the frame's slide")
        Find.same(named("startHandle").visible && named("endHandle").visible, true, "handles on a held word")
        Find.same(named("type").enabled && named("cut").enabled, true, "tools for a held word")
        Find.same(named("size").value, "30", "size shown")
        Find.same(named("background").value, "None", "background shown")
        var gap = place(2, { x: 100, y: 0 })
        send(function() {
            body.tap(gap.x, gap.y - 10)
            Find.same(body.hold(gap.x, gap.y - 10), false, "hold on the tools")
        })
        Find.same(file.moving, false, "steps asked for by a tap on the tools")
        press("bold")
    }

    function boldPressed() {
        Find.same(named("bold").lit, true, "light on the bold button")
        Find.same(named("undo").enabled, true, "undo after a change")
        press("copy")
        Find.same(Clipboard.text, "Built", "copied text")
        send(function() { file.undo() })
    }

    function row(slide) {
        for (var i = 0; i < flick.contentItem.children.length; ++i) {
            var found = flick.contentItem.children[i]
            if (Find.named(found, "slide") && found.number === slide)
                return found
        }
        return null
    }

    function allStayBright() {
        Find.same(Find.named(row(2), "slide").opacity + " " + Find.named(row(1), "slide").opacity, "1 1", "slides beside the held one stay as bright as it")
        stepBefore = file.lastStep - 1
        return true
    }

    function holdBelowTheGap() {
        flick.contentY = body.top(1)
        viewBefore = body.top(2) - flick.contentY
        send(function() { hold(2, title) })
    }

    function slideStaysUnderTheFinger() {
        Find.same(body.held, 2, "slide held below the open gap")
        near(body.top(2) - flick.contentY, viewBefore, "place of the slide under the finger once the gap is shut")
        send(function() { named("touch").leave() })
    }

    function lowerSlideHeld() {
        gapUnder(2, "below the first one")
        flick.contentY = 0
        body.startsAfter = body.count
        holdAndLetGo(1, line)
    }

    function stretchToTheLineBelow() {
        Find.same(body.startsAfter, -1, "typing on a new slide still awaited")
        Find.same(named("bold").lit, false, "light on the bold button after undo")
        send(function() {
            var touch = hold(1, line)
            var below = place(1, { x: 300, y: 270 })
            touch.move(below.x, below.y)
            touch.leave()
        })
    }

    function stretched() {
        Find.same(file.selectedText().indexOf("Built in 1998\nEast"), 0, "text after a finger moved on")
        send(function() {
            body.grab(false)
            var spot = { x: file.end.x - 60, y: file.end.y + file.end.height / 2 }
            named("startHandle").movedTo(spot.x * body.zoom, spot.y * body.zoom)
            named("startHandle").held = true
            named("startHandle").held = false
        })
    }

    function pullTheStart() {
        Find.same(file.selectedText().indexOf("Built"), -1, "text after its start was pulled on")
        Find.same(file.selectedText().length > 0, true, "text left after its start was pulled on")
        holdAndLetGo(1, line)
    }

    function cutTheWord() {
        send(function() { press("cut") })
    }

    function wordIsCut() {
        Find.same(file.selecting, false, "selection after cutting")
        Find.same(file.caret.y > 170, true, "caret still in the box the word was cut from")
        holdAndLetGo(1, title)
    }

    function pasteOverTheWord() {
        send(function() { press("paste") })
    }

    function wordIsPasted() {
        Find.same(file.pageName(1), "Built outer jetty", "title after pasting over its first word")
        file.undo()
        send(function() { file.undo() })
    }

    function cutAndPasteUndone() {
        Find.same(file.pageName(1), "The outer jetty", "title after undoing")
        holdAndLetGo(1, line)
    }

    function startPulled() {
        Find.same(file.selectedText(), "Built", "word held again")
        send(function() { press("type") })
    }

    function caretBehindTheWord() {
        Find.same(motion.open, false, "gap while typing")
        Find.same(file.selecting, false, "selection while typing")
        Find.same(named("caret").visible && named("caretHandle").visible, true, "caret while typing")
        var keys = named("keys")
        near(keys.x, file.caret.x * body.zoom, "caret across")
        near(keys.y, file.caret.y * body.zoom, "caret down")
        file.paste("!")
        send(function() { tap(1, title) })
    }

    function titleTapped() {
        Find.same(file.pageName(1), "The outer jetty", "title of the slide")
        Find.same(file.caret.y < 170, true, "caret in the title after a tap on it")
        var viewer = row(1)
        page.height = 400
        Find.same(row(1) === viewer, true, "slide kept on the screen when the keyboard opens")
        var y = named("keys").mapToItem(flick, 0, 0).y
        Find.same(y >= 0 && y + named("keys").height <= flick.height, true, "caret in sight above a keyboard")
        page.height = 960
        send(function() { tap(0, title) })
        Find.same(body.writing || motion.open || motion.moving, false, "typing or tools after a tap on another slide")
    }

    function holdAgain() {
        Find.same(current, page, "page after a tap on another slide while typing")
        holdAndLetGo(1, line)
    }

    function typeAgain() {
        send(function() { press("type") })
    }

    function tapBesideTheText() {
        send(function() { tap(1, nowhere) })
    }

    function slideLeft() {
        Find.same(body.writing, false, "writing after a tap beside the text")
        Find.same(named("heldSlide").visible, false, "frame after a tap beside the text")
        stepBefore = file.lastStep - 1
    }

    function nothingShown() {
        Find.same(current, page, "page after a tap beside the text")
        holdAndLetGo(1, title)
    }

    function tapBesideClosesTheGap() {
        Find.same(file.selectedText(), "The", "word held in the title")
        send(function() { tap(1, line) })
    }

    function holdEmptyPlace() {
        Find.same(current, page, "page after a tap that closed the gap")
        holdAndLetGo(1, nowhere)
    }

    function toolsWithoutText() {
        gapUnder(1, "without text")
        Find.same(["type", "cut", "copy", "paste", "bold", "color", "align", "size"].filter(function(name) {
            return named(name).enabled
        }).join(), "", "tools for text on a slide held beside its text")
        Find.same(named("background").enabled, true, "background on a slide held beside its text")
        press("more")
    }

    function moreShown() {
        return current !== page && !!Find.named(current, "duplicate") && !pageStack.busy
    }

    function moreWithoutText() {
        Find.same(Find.named(current, "clear").visible, false, "text tools on the page with more beside the text")
        Find.same(Find.named(Find.named(current, "move"), "value").text, "2 of 5", "place of the slide")
        viewerBefore = row(1)
        page.statusChanged.connect(focusNotTaken)
        send(function() { Find.named(current, "new").clicked(null) })
    }

    function newSlideAsksForItsTitle() {
        Find.same(body.count, 6, "slides after a new one")
        Find.same(body.held, 2, "place of the new slide")
        Find.same(backInFront, true, "page back in front before typing")
        Find.same(row(1) === viewerBefore, true, "slide kept on the screen when another is added")
        Find.same(motion.open, false, "gap on a new slide")
        var y = named("keys").mapToItem(flick, 0, 0).y
        Find.same(y >= 0 && y < flick.height, true, "title of the new slide in sight")
        Find.same(named("blank").text, "Text", "name on the empty box")
        send(function() { file.paste("Winter") })
    }

    function titleIsTyped() {
        Find.same(file.pageName(2), "Winter", "title typed on the new slide")
        var blank = file.slide.blanks[0].area
        send(function() { tap(2, { x: blank.x + blank.width / 2, y: blank.y + blank.height / 2 }) })
    }

    function bodyIsTapped() {
        Find.same(file.slide.blanks.length, 0, "names on empty boxes while the last one is written in")
        Find.same(body.writing, true, "writing in the box that was tapped")
        stepBefore = file.lastStep - 1
        named("keys").focus = false
    }

    function keyboardSwipedAway() {
        gapUnder(2, "after the keyboard was swiped away")
        Find.same(named("caret").visible, true, "caret while the tools are open")
        Find.same(named("caretHandle").visible, true, "caret handle while the tools are open")
        clickCaretHandle(named("caretHandle").width / 2, Theme.paddingLarge)
    }

    function clickCaretHandle(px, py) {
        named("caretHandle").click(px, py)
    }

    function tapBesideTheCaret() {
        Find.same(motion.open, false, "tools shut by a tap on the caret handle")
        send(function() { clickCaretHandle(named("caretHandle").width - 1, 1) })
        Find.same(file.moving, true, "tap beside the caret handle goes to the text")
    }

    function toolsByTheCaretHandle() {
        clickCaretHandle(named("caretHandle").width / 2, Theme.paddingLarge)
        Find.same(body.writing, false, "typing after a tap on the caret handle")
    }

    function openMore() {
        press("more")
    }

    function moreWithText() {
        Find.same(Find.named(current, "clear").visible, true, "text tools on the page with more inside a text")
        Find.named(current, "move").clicked(null)
    }

    function placesShown() {
        return !!current.choices && !pageStack.busy
    }

    function pickLastPlace() {
        var list = Find.named(current, "choices")
        Find.same(current.current + " " + current.choices[current.current].name, "2 Winter", "place of the slide in the list")
        list.currentIndex = 5
        send(function() { list.currentItem.clicked(null) })
    }

    function slideMoved() {
        var top = body.top(body.held) - flick.contentY
        Find.same(top >= 0 && top + body.slideHeight <= flick.height, true, "moved slide in sight")
        gapUnder(5, "after it was moved")
        Find.same(file.pageName(5), "Winter", "title of the moved slide")
        near(flick.contentY, Math.max(flick.contentY, motion.at + motion.size - flick.height), "gap in sight after the move")
        press("more")
    }

    function hide() {
        Find.same(Find.named(current, "hide").text, "Hide slide", "words before hiding")
        send(function() { Find.named(current, "hide").clicked(null) })
    }

    function slideHidden() {
        Find.same(file.isHidden(5), true, "slide hidden")
        var words = []
        for (var i = 0; i < flick.contentItem.children.length; ++i) {
            var row = flick.contentItem.children[i]
            if (Find.named(row, "isHidden") && row.visible && row.number >= 4)
                words.push(row.number + Find.named(row, "isHidden").text)
        }
        Find.same(words.sort().join(), "4,5Hidden", "words below hidden slides")
        press("more")
    }

    function remove() {
        Find.same(Find.named(current, "hide").text, "Show slide", "words before showing")
        send(function() { Find.named(current, "delete").clicked(null) })
    }

    function slideDeleted() {
        Find.same(body.count, 5, "slides after one was deleted")
        flick.contentY = 0
        send(function() { Find.named(body, "undo").clicked(null) })
    }

    function slideIsBack() {
        Find.same(body.count, 6, "slides after the deleted one came back")
        near(flick.contentY, 6 * body.step - body.labelHeight - flick.height, "slide that came back in sight")
        holdAndLetGo(4, nowhere)
    }

    function openBackground() {
        press("background")
    }

    function colorsShown() {
        return current !== page && !!Find.named(current, "none") && !pageStack.busy
    }

    function pickColor() {
        revisionBefore = file.revision
        send(function() { current.chosen("#ffcc00") })
    }

    function colorShown() {
        gapUnder(4, "after a background was picked")
        Find.same(file.revision > revisionBefore, true, "slide drawn anew after a background was picked")
        Find.same(named("background").swatch, "#ffcc00", "background shown")
        page.width = 800
        file.changeSlide("move", "3")
        stepBefore = file.lastStep
    }

    function wider() {
        gapUnder(3, "on a wider page")
        body.enlarged = 2
        file.changeSlide("move", "2")
        stepBefore = file.lastStep
    }

    function gapFollowsTheSlides() {
        gapUnder(2, "of larger slides")
        near(named("gap").width, page.width, "width of the tools")
        near(named("heldSlide").width, 2 * page.width, "width of the held slide")
        body.enlarged = 1
        page.width = 540
        page.height = 960
        holdAndLetGo(4, title)
    }

    function turnWithAWordHeld() {
        page.width = 960
        page.height = 540
        viewBefore = flick.contentY
    }

    function focusNotTaken() {
        if (page.status !== PageStatus.Active)
            return
        page.statusChanged.disconnect(focusNotTaken)
        backInFront = true
        Find.same(body.writing, false, "typing while Silica still hands out the focus")
    }

    function opening() {
        return motion.open && motion.moving
    }

    function viewMoved() {
        return gapOpen() && flick.contentY !== viewBefore
    }

    function toolsAndWordInSight() {
        Find.same(body.toolsFit, false, "slide and tools together on a turned phone")
        var tools = named("gap").mapToItem(flick, 0, 0).y
        near(tools + motion.size, body.room, "tools at the bottom of a turned phone")
        var word = named("heldSlide").mapToItem(flick, 0, (file.end.y + file.end.height) * body.zoom).y
        Find.same(word > 0 && word <= tools, true, "held word above the tools on a turned phone")
        near(named("heldSlide").height, body.toolsAt - body.top(body.held), "held slide ends where the tools cover it")
        Find.same(named("heldSlide").clip, true, "marks end where the tools cover the slide")
        near(row(body.held).height, body.toolsAt - body.top(body.held), "picture of the slide ends where the tools cover it")
        var top = flick.contentY + tools
        Find.same(body.coveredAt(top + 5), true, "tools take the finger")
        stepBefore = file.lastStep
        body.tap(100, top + 5)
        Find.same(file.moving, false, "steps asked for by a tap on the tools of a turned phone")
        flick.contentY = motion.at
        near(named("gap").y, motion.at, "tools under their slide once scrolled there")
        flick.contentY = 0
        send(function() { named("tools").change("move", "5", page) })
    }

    function movedSlideInSight() {
        Find.same(body.held, 5, "place of the slide moved on a turned phone")
        near(flick.contentY, body.top(5), "slide moved on a turned phone in sight")
        send(function() { body.leave() })
    }

    function slideStaysCut() {
        motion.cut = 6
        motion.size = 100
        Find.same(body.held, -1, "slide held while the tools close")
        near(row(5).height, body.toolsAt - 5 * body.step, "picture of the slide ends at tools that still close")
        Find.same(row(5).height < body.step, true, "tools over the slide while they close")
    }

    function look() {
        if (body && body.writing && page.status !== PageStatus.Active)
            Find.same(false, true, "typing waits until the page is in front")
        if (body && body.typesSoon && (motion.open || motion.next >= 0))
            Find.same(true, false, "tools open before typing starts")
        if (!steps[done].until())
            return
        if (steps[done].check() === false)
            return
        done += 1
        reachedEnd = done === steps.length
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/DocumentPage.qml")
    Component.onCompleted: {
        pageStack.currentPage.width = 540
        pageStack.currentPage.height = 960
        pageStack.currentPage.fileName = "notes.pptx"
        pageStack.currentPage.path = folder + "notes.pptx"
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: window.look()
    }
}
