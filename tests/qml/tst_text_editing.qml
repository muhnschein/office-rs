// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int done
    property int stepBefore
    property real cutBefore
    property real endBefore
    property bool boldBefore
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property Item current: pageStack.currentPage
    property Item page
    property Item body
    property Item motion
    property Item tools
    property QtObject file
    property real placeBefore
    property var spotBefore
    readonly property var steps: [
        { until: opened, check: holdWhileReading },
        { until: gapOpen, check: toolsFromTheFirstHold },
        { until: moreShown, check: shareFromMore },
        { until: backOnPage, check: tapAfterReading },
        { until: gapShutAfterTap, check: caretStands },
        { until: gapOpen, check: wordHeld },
        { until: gapOpen, check: passageStretched },
        { until: gapOpen, check: startIsPastEnd },
        { until: gapOpen, check: pressBold },
        { until: gapOpen, check: boldLit },
        { until: pickerShown, check: pickSize },
        { until: sizePicked, check: gapFollowsTallerLine },
        { until: laidOutAgain, check: gapFollowsNarrowPage },
        { until: colorPageShown, check: pickAutomatic },
        { until: backOnPage, check: openMore },
        { until: moreShown, check: pickRight },
        { until: rightPicked, check: cutWord },
        { until: answered, check: wordIsCut },
        { until: answered, check: cutIsUndone },
        { until: gapOpen, check: stretchByFinger },
        { until: gapOpen, check: stretchedByFinger },
        { until: gapOpen, check: holdNearTheEdge },
        { until: scrolledAway, check: fingerIsTakenAway },
        { until: gapOpen, check: takeHandleNearTheEdge },
        { until: enlarged, check: pullToTheEdge },
        { until: scrolledAway, check: handleIsTakenAway },
        { until: gapOpen, check: whiten },
        { until: gapOpen, check: lightMarkers },
        { until: gapOpen, check: tapAtTheTop },
        { until: answered, check: breakLine },
        { until: answered, check: breakLineAgain },
        { until: answered, check: holdEmptyLine },
        { until: gapOpen, check: emptyLineTakesCaret },
        { until: answered, check: keyboardSwipedAway },
        { until: gapOpen, check: readingAgain },
        { until: farDown, check: caretStaysInSight },
        { until: answered, check: caretInTheLastLine },
        { until: gapOpen, check: scrolledToTheEnd },
        { until: gapShutAfterTap, check: tapHandle },
        { until: gapOpen, check: toolsAtCaret },
        { until: gapOpen, check: boldAtCaret },
        { until: gapShutAfterTap, check: pastedAtCaret },
        { until: gapShutAfterTap, check: openToolsAgain },
        { until: gapOpen, check: shutToolsByHandle },
        { until: gapOpen, check: dragHandleWithTools },
        { until: gapShutAfterTap, check: writingAfterDrag },
        { until: gapShutAfterTap, check: holdAtTheCaret },
        { until: gapOpen, check: wordAtTheCaretHeld }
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

    function gapShut() {
        return !motion.open && !motion.moving && motion.reserved === 0
    }

    function gapShutAfterTap() {
        return answered() && gapShut()
    }

    function lowest() {
        return (file.end.y + file.end.height) * body.zoom
    }

    function holdWord() {
        send(function() {
            body.hold(40 * body.zoom, motion.toView(40 * body.zoom))
            body.letGo()
        })
    }

    function holdLowerWord() {
        send(function() {
            body.hold(40 * body.zoom, 440 * body.zoom)
            body.letGo()
        })
    }

    function pull(end, x, y) {
        send(function() {
            body.grab(end)
            Find.named(body, end ? "endHandle" : "startHandle").movedTo(x * body.zoom, motion.toView(y * body.zoom))
            body.letGo()
        })
    }

    function opened() {
        var found = current ? Find.named(current, "body") : null
        if (!found || !found.item || !found.item.document.writing || pageStack.busy)
            return false
        page = current
        Find.same(page.width, 540, "width of the page")
        body = found.item
        motion = Find.named(body, "motion")
        tools = Find.named(body, "tools")
        file = body.document
        return true
    }

    function holdWhileReading() {
        Find.same(Find.named(body, "strip").shown, false, "undo strip while reading")
        Find.same(Find.named(body, "caret").visible, false, "caret while reading")
        var touch = Find.named(body, "touch")
        var word = 40 * body.zoom
        touch.press(word, word)
        touch.hold(word, word + 2 * Theme.startDragDistance)
        touch.release(word, word + 2 * Theme.startDragDistance)
        Find.same(file.moving, false, "text asked for anything by a slow swipe")
        holdWord()
    }

    function toolsFromTheFirstHold() {
        Find.same(Find.named(tools, "readingTools").visible, false, "tools for reading in a text that can be changed")
        Find.same(Find.named(tools, "writingTools").visible, true, "tools for writing before the keyboard was ever shown")
        Find.same(motion.size, motion.fullSize, "height of the gap after the first hold")
        Find.same(tools.height, 3 * Theme.itemSizeSmall, "height of the tools after the first hold")
        tools.sharing = shares
        Find.named(tools, "more").clicked(null)
    }

    function shareFromMore() {
        Find.same(Find.named(current, "searchHeld").visible, true, "search for the held words among the rarer tools")
        Find.named(current, "shareHeld").clicked(null)
        Find.same(shares.asked, 1, "times shared")
        Find.same(shares.resources[0].data, "The", "shared text")
    }

    function tapAfterReading() {
        Find.same(motion.open, true, "tools after sharing")
        send(function() {
            var touch = Find.named(body, "touch")
            var word = 40 * body.zoom
            touch.press(word, word)
            touch.release(word, word)
        })
    }

    function caretStands() {
        var header = Find.named(body, "header")
        var strip = Find.named(body, "strip")
        Find.same(Find.named(body, "flick").y, header.height, "top of the text below the title")
        Find.same(header.leftMargin, Theme.horizontalPageMargin, "room for the title without undo")
        var handle = Find.named(body, "caretHandle")
        var keys = Find.named(body, "keys")
        Find.same(keys.focus, true, "keyboard's focus after a tap")
        Find.same(handle.visible, true, "caret can be dragged after a tap")
        Find.same(keys.x, file.caret.x * body.zoom, "caret's place across")
        Find.same(keys.y, file.caret.y * body.zoom, "caret's place down")
        Find.same(strip.shown + " " + strip.visible, "false false", "undo before any change")
        Find.same(motion.open, false, "gap after a tap")
        holdWord()
        Find.same(keys.focus, false, "keyboard's focus while a word is held")
    }

    function wordHeld() {
        Find.same(Find.named(tools, "writingTools").visible, true, "tools for writing after a hold while writing")
        Find.same(tools.height, 3 * Theme.itemSizeSmall, "height of the tools for writing")
        Find.same(file.selectedText(), "The", "held word")
        Find.same(Find.named(tools, "cut").enabled, true, "Cut with a held word")
        Find.same(motion.at, lowest(), "gap right at the lower end of the word's line")
        Find.same(motion.size, motion.fullSize, "height of the open gap")
        Find.same(motion.at >= lowest(), true, "gap below the word")
        Find.same(motion.at - lowest() < file.end.height * body.zoom, true, "gap right below the word")
        Find.same(body.marks.length, 1, "marks on one word")
        stepBefore = file.lastStep
        body.tap(motion.at + 10, motion.at + 10)
        Find.same(body.hold(40 * body.zoom, motion.at + 10), false, "hold on the tools")
        Find.same(file.moving, false, "text asked for anything by a tap and a hold on the tools")
        Find.same(Find.named(body, "keys").focus, false, "keyboard's focus after a tap on the tools")
        cutBefore = motion.at
        pull(true, 60, 200)
    }

    function passageStretched() {
        Find.same(file.selectedText().indexOf("The allotment in spring\n"), 0, "passage starts at the held word")
        Find.same(motion.at > cutBefore, true, "gap below the longer passage")
        Find.same(motion.at >= lowest(), true, "gap below the last line")
        Find.named(tools, "copy").clicked(null)
        Find.same(Clipboard.text, file.selectedText(), "copied text")
        endBefore = file.end.y
        pull(false, 60, 400)
    }

    function startIsPastEnd() {
        Find.same(file.start.y, endBefore, "start of the passage once its start was pulled past its end")
        Find.same(file.end.y > endBefore, true, "end of the passage once its start was pulled past its end")
        holdWord()
    }

    function pressBold() {
        boldBefore = file.look.bold
        send(function() { Find.named(tools, "bold").clicked(null) })
    }

    function boldLit() {
        Find.same(file.look.bold, !boldBefore, "bold after its button")
        Find.same(Find.named(tools, "bold").lit, !boldBefore, "light on the bold button")
        Find.same(file.selectedText(), "The", "word held after the bold button")
        Find.same(Find.named(tools, "size").value, String(file.look.size), "size shown in the gap")
        send(function() { Find.named(tools, "size").clicked(null) })
    }

    function pickerShown() {
        return current !== page && !!Find.named(current, "choices") && !pageStack.busy
    }

    function pickSize() {
        Find.same(Find.named(current, "anySize").text, String(file.look.size), "size in the field")
        var list = Find.named(current, "choices")
        list.currentIndex = list.count - 1
        cutBefore = motion.at
        list.currentItem.clicked(null)
    }

    function sizePicked() {
        return backOnPage() && answered()
    }

    function gapFollowsTallerLine() {
        Find.same(file.look.size, 72, "picked size")
        Find.same(motion.open, true, "gap after picking a size")
        Find.same(file.selectedText(), "The", "word held after picking a size")
        Find.same(motion.at > cutBefore, true, "gap goes down with the taller line")
        Find.same(motion.at >= lowest(), true, "gap below the taller line")
        cutBefore = file.revision
        page.width = page.width / 2
    }

    function laidOutAgain() {
        return file.revision > cutBefore && !motion.moving
    }

    function gapFollowsNarrowPage() {
        Find.same(motion.open, true, "gap after the page became narrower")
        Find.same(file.selectedText(), "The", "word held after the page became narrower")
        Find.same(Math.abs(motion.at - body.lowest() * body.zoom) < 1, true, "gap below the word on the narrower page")
        Find.named(tools, "color").clicked(null)
    }

    function colorPageShown() {
        return current !== page && !!Find.named(current, "none") && !pageStack.busy
    }

    function pickAutomatic() {
        send(function() { Find.named(current, "none").clicked(null) })
    }

    function backOnPage() {
        return current === page && !pageStack.busy && !file.moving
    }

    function openMore() {
        Find.same(file.look.color, "", "automatic colour")
        Find.same(motion.open, true, "gap after picking a colour")
        Find.named(tools, "more").clicked(null)
    }

    function moreShown() {
        return current !== page && !!Find.named(current, "clear") && !pageStack.busy
    }

    function pickRight() {
        Find.same(Find.named(current, "align").value, "Left", "alignment on the page with more")
        Find.same(Find.named(current, "above").visible, false, "rows of a table outside a table")
        send(function() { Find.named(current, "align").menu._contentColumn.children[2].clicked() })
    }

    function rightPicked() {
        return backOnPage() && answered()
    }

    function cutWord() {
        Find.same(file.look.align, "right", "picked alignment")
        Find.same(motion.open, true, "gap after picking an alignment")
        Find.same(pageStack.depth, 1, "pages left after a choice two pages away")
        send(function() { Find.named(tools, "cut").clicked(null) })
        Find.same(Clipboard.text, "The", "text on the clipboard after cutting")
    }

    function wordIsCut() {
        Find.same(file.selecting, false, "selection after cutting")
        Find.named(tools, "cut").clicked(null)
        Find.named(tools, "copy").clicked(null)
        Find.same(Clipboard.text, "The", "text on the clipboard after a second tap on Cut")
        Find.same(motion.open, false, "gap after cutting")
        Find.same(body.writing, true, "writing after cutting")
        page.width = 540
        send(function() { Find.named(body, "undo").clicked(null) })
    }

    function cutIsUndone() {
        Find.same(file.canRedo, true, "redo after an undo")
        Find.same(Find.named(body, "redo").enabled, true, "redo button after an undo")
        var header = Find.named(body, "header")
        var strip = Find.named(body, "strip")
        Find.same(strip.y >= 0 && strip.y + strip.height <= header.height, true, "redo beside the title")
        Find.same(header.leftMargin, strip.x + strip.width, "room for the title beside redo")
        send(function() { body.tap(40 * body.zoom, motion.toView(40 * body.zoom)) })
        holdWord()
    }

    function holdByFinger(x, y) {
        var touch = Find.named(body, "touch")
        touch.press(x, y)
        touch.hold(x, y)
        return touch
    }

    function stretchByFinger() {
        spotBefore = { x: 40 * body.zoom, y: 440 * body.zoom }
        send(function() {
            var touch = holdByFinger(spotBefore.x, spotBefore.y)
            Find.same(touch.preventStealing, true, "held finger kept from the page")
            Find.same(page.backNavigation, false, "back swipe while a word is held")
            touch.move(spotBefore.x + Theme.startDragDistance / 2, spotBefore.y)
            Find.same(touch.dragging, false, "drag after a tremble of the finger")
            touch.move(spotBefore.x, spotBefore.y + 60 * body.zoom)
            touch.leave()
            Find.same(touch.preventStealing, false, "finger kept from the page after it is gone")
        })
    }

    function stretchedByFinger() {
        Find.same(/\S\s+\S/.test(file.selectedText()), true, "passage after a held finger moved down")
        stepBefore = file.lastStep
        var touch = Find.named(body, "touch")
        touch.press(spotBefore.x, spotBefore.y)
        touch.move(spotBefore.x, spotBefore.y + 200)
        Find.same(file.moving, false, "text asked for anything by a swipe after a held finger")
        var flick = Find.named(body, "flick")
        flick.contentY = 0
        send(function() {
            holdByFinger(spotBefore.x, 100 * body.zoom)
            touch.leave()
        })
    }

    function holdNearTheEdge() {
        var flick = Find.named(body, "flick")
        var edge = flick.height - 5
        placeBefore = flick.contentY
        send(function() {
            var touch = holdByFinger(spotBefore.x, placeBefore + edge - 3 * Theme.startDragDistance)
            touch.move(spotBefore.x, placeBefore + edge - 5 * Theme.startDragDistance)
            Find.same(body.scrolling, false, "scrolling after the finger moved away from the edge")
            touch.move(spotBefore.x, placeBefore + edge)
            Find.same(body.scrolling, true, "scrolling after the finger moved to the edge")
        })
    }

    function scrolledAway() {
        return Find.named(body, "flick").contentY > placeBefore + Theme.paddingLarge
    }

    function fingerIsTakenAway() {
        Find.named(body, "touch").leave()
        Find.same(body.scrolling, false, "scrolling without a finger")
    }

    function takeHandleNearTheEdge() {
        var flick = Find.named(body, "flick")
        var handle = Find.named(body, "endHandle")
        flick.contentY = file.end.y * body.zoom + handle.height - flick.height
        placeBefore = flick.contentY
        var x = handle.width / 2
        send(function() {
            handle.take(x, handle.middle)
            Find.same(handle.held, true, "marker held as soon as it is touched")
            Find.same(body.scrolling, false, "scrolling after a marker near the edge was touched")
        })
    }

    function enlarged() {
        return !window._contentScale.animationRunning && answered()
    }

    function pullToTheEdge() {
        var handle = Find.named(body, "endHandle")
        Find.same(window._contentScale.xScale + " " + window._contentScale.yScale, "2 2", "size of the page while a marker is held")
        Find.same(Find.named(Find.named(body, "startHandle"), "dot").width, 2, "width of the other marker while one is held")
        Find.same(Find.named(body, "pinch").enabled, false, "zoom by two fingers while a marker is held")
        var flick = Find.named(body, "flick")
        var low = flick.contentY + flick.height - 5
        body.pull(file.end.x * body.zoom, file.end.y * body.zoom, low)
        Find.same(body.scrolling, true, "scrolling with the finger near the edge of a page in its own size")
        body.pull(file.end.x * body.zoom, file.end.y * body.zoom, low, 0)
        Find.same(body.scrolling, false, "scrolling with the finger away from the edge of the screen")
        for (var i = 0; i < 20 && !body.scrolling; ++i) {
            var at = handle.mapFromItem(body, body.width / 2, body.height - 5 + i)
            handle.move(at.x, at.y)
        }
        Find.same(body.scrolling, true, "scrolling after a marker was pulled to the edge")
    }

    function handleIsTakenAway() {
        Find.named(body, "endHandle").held = false
        Find.same(body.scrolling, false, "scrolling without a finger on the handle")
        Find.same(inks(), new Array(4).join(Theme.darkPrimaryColor + " "), "colours of the markers and the caret beside dark letters")
    }

    function inks() {
        return [Find.named(body, "startHandle").ink, Find.named(body, "endHandle").ink, Find.named(body, "caret").color].map(function(color) {
            return color + " "
        }).join("")
    }

    function whiten() {
        send(function() { file.format("color", "#ffffff") })
    }

    function lightMarkers() {
        Find.same(inks(), new Array(4).join(Theme.lightPrimaryColor + " "), "colours of the markers and the caret beside white letters")
        send(function() { file.undo() })
    }

    function tapAtTheTop() {
        Find.named(body, "flick").contentY = 0
        send(function() { body.tap(40 * body.zoom, 40 * body.zoom) })
    }

    function breakLine() {
        send(function() { file.paste("\n") })
    }

    function breakLineAgain() {
        spotBefore = file.caret
        breakLine()
    }

    function holdEmptyLine() {
        Find.same(file.caret.y > spotBefore.y, true, "caret below the empty line")
        var line = (spotBefore.y + file.caret.y) / 2
        placeBefore = line
        send(function() {
            var touch = holdByFinger(40 * body.zoom, motion.toView(line * body.zoom))
            Find.same(body.writing, false, "writing while an empty line is held")
            touch.leave()
        })
    }

    function emptyLineTakesCaret() {
        Find.same(file.selecting, false, "selection after holding an empty line")
        Find.same(body.caretTools + " " + body.writing, "true false", "tools at the caret after holding an empty line")
        Find.same(Find.named(tools, "paste").visible && Find.named(tools, "writingTools").visible, true, "way to paste into an empty line")
        Find.same(file.caret.y < placeBefore && placeBefore < file.caret.y + file.caret.height, true, "caret on the held empty line")
    }

    function keyboardSwipedAway() {
        Find.named(body, "keys").focus = false
        Find.same(body.writing, false, "writing after the keyboard was swiped away")
        Find.same(Find.named(body, "strip").shown, true, "undo strip while there is something to undo")
        holdLowerWord()
    }

    function readingAgain() {
        Find.same(Find.named(tools, "writingTools").visible, true, "tools for writing after the keyboard was swiped away")
        page.height = 400
        send(function() { body.tap(40 * body.zoom, motion.toView(1200 * body.zoom)) })
    }

    function farDown() {
        return answered()
    }

    function caretStaysInSight() {
        var flick = Find.named(body, "flick")
        var keys = Find.named(body, "keys")
        var y = keys.mapToItem(flick, 0, 0).y
        Find.same(keys.y > page.height, true, "caret far down the page")
        Find.same(y >= 0 && y + keys.height <= flick.height, true, "caret's line in sight")
        page.height = 300
        y = keys.mapToItem(flick, 0, 0).y
        Find.same(y >= 0 && y + keys.height <= flick.height, true, "caret's line in sight once the page got shorter")
        tapBelowTheText()
    }

    function tapBelowTheText() {
        var end = file.pageHeight(0) * body.zoom
        page.height = 2 * end
        var flick = Find.named(body, "flick")
        Find.same(flick.contentHeight, flick.height, "paper as high as the page below a short text")
        Find.same(Find.named(body, "touch").height, flick.height, "place to tap below a short text")
        send(function() { body.tap(40 * body.zoom, flick.height - 5) })
    }

    function caretInTheLastLine() {
        Find.same(file.caret.y > file.pageHeight(0) * 0.9, true, "caret in the last line after a tap below the text")
        holdLowerWord()
    }

    function scrolledToTheEnd() {
        var flick = Find.named(body, "flick")
        body.scrollTo(2 * flick.contentHeight)
        Find.same(flick.contentY, motion.size, "end of a short text with the tools open")
        send(function() { body.tap(40 * body.zoom, 40 * body.zoom) })
    }

    function tapHandle() {
        var handle = Find.named(body, "caretHandle")
        handle.take(handle.width / 2, 5)
        handle.move(handle.width / 2, 4 + Theme.startDragDistance)
        Find.same(handle.held, false, "caret handle dragged by a tremble of the finger")
        stepBefore = file.lastStep - 1
        handle.click(handle.width / 2, Theme.paddingLarge)
        Find.same(body.writing, false, "keyboard's focus while the tools stand at the caret")
    }

    function toolsAtCaret() {
        Find.same(Find.named(tools, "writingTools").visible, true, "tools for writing at the caret")
        Find.same(Find.named(tools, "cut").enabled, false, "Cut without held words")
        Find.same(Find.named(tools, "copy").enabled, false, "Copy without held words")
        Find.same(Find.named(tools, "paste").enabled, true, "Paste at the caret")
        Find.same(Find.named(body, "caret").visible, true, "caret above its tools")
        Find.same(motion.at, (file.caret.y + file.caret.height) * body.zoom, "tools right below the caret's line")
        boldBefore = file.look.bold
        send(function() { Find.named(tools, "bold").clicked(null) })
    }

    function boldAtCaret() {
        Find.same(file.look.bold, !boldBefore, "bold for the next letters")
        Find.same(body.caretTools, true, "tools at the caret after bold")
        cutBefore = file.revision
        send(function() { Find.named(tools, "paste").clicked(null) })
    }

    function pastedAtCaret() {
        Find.same(file.revision > cutBefore, true, "text drawn anew after a paste at the caret")
        Find.same(body.writing, true, "writing after a paste at the caret")
        var handle = Find.named(body, "caretHandle")
        send(function() { handle.click(1, Theme.paddingLarge) })
        Find.same(body.writing && file.moving, true, "tap beside the caret handle goes to the text")
    }

    function openToolsAgain() {
        stepBefore = file.lastStep - 1
        clickCaretHandle()
    }

    function shutToolsByHandle() {
        clickCaretHandle()
        Find.same(body.writing, true, "writing after a second tap on the caret handle")
        clickCaretHandle()
        body.refold()
        Find.same(body.caretTools, true, "tools on their way after a tap while they shut")
    }

    function clickCaretHandle() {
        var handle = Find.named(body, "caretHandle")
        handle.click(handle.width / 2, Theme.paddingLarge)
    }

    function dragHandleWithTools() {
        var handle = Find.named(body, "caretHandle")
        send(function() {
            handle.take(handle.width / 2, 5)
            handle.move(handle.width / 2, 5 + Theme.startDragDistance)
        })
        Find.same(handle.held, true, "caret handle dragged")
        Find.same(motion.open, false, "tools while the caret is dragged")
        Find.same(Find.named(body, "caret").visible, true, "caret while it is dragged from its tools")
        handle.held = false
        handle.click(handle.width / 2, Theme.paddingLarge)
    }

    function writingAfterDrag() {
        Find.same(body.writing, true, "writing after the caret was dragged")
        send(function() { body.tap(40 * body.zoom, 40 * body.zoom) })
    }

    function holdAtTheCaret() {
        var handle = Find.named(body, "caretHandle")
        send(function() {
            handle.take(handle.width / 2, handle.middle)
            handle.stay(handle.width / 2, handle.middle)
            handle.kept = false
        })
    }

    function wordAtTheCaretHeld() {
        Find.same(file.selecting && /^\S+$/.test(file.selectedText()), true, "word held at the caret (" + file.selectedText() + ")")
    }

    function draw() {
        if (body && body.waiting)
            Find.named(body, "view").whole(body.revision)
    }

    function look() {
        draw()
        if (!steps[done].until())
            return
        if (steps[done].check() === false)
            return
        done += 1
        reachedEnd = done === steps.length
    }

    QtObject {
        id: shares

        property int asked
        property string mimeType: "text/plain"
        property var resources

        function trigger() {
            asked += 1
        }
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/DocumentPage.qml")
    Component.onCompleted: {
        pageStack.currentPage.width = 540
        pageStack.currentPage.height = 960
        pageStack.currentPage.fileName = "letter.docx"
        pageStack.currentPage.path = folder + "letter.docx"
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: window.look()
    }
}
