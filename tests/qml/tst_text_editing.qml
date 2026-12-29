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
    readonly property var steps: [
        { until: opened, check: tapWord },
        { until: answered, check: caretStands },
        { until: gapOpen, check: wordHeld },
        { until: gapOpen, check: passageStretched },
        { until: gapOpen, check: startIsPastEnd },
        { until: gapOpen, check: pressBold },
        { until: gapOpen, check: boldLit },
        { until: pickerShown, check: pickSize },
        { until: sizePicked, check: gapFollowsTallerLine },
        { until: laidOutAgain, check: gapFollowsNarrowPage },
        { until: colorPageShown, check: pickAutomatic },
        { until: backOnPage, check: cutWord },
        { until: answered, check: wordIsCut },
        { until: answered, check: cutIsUndone },
        { until: gapOpen, check: typeOverSelection },
        { until: gapShut, check: keyboardOverSelection },
        { until: gapOpen, check: gapReplacesKeyboard },
        { until: gapShut, check: keyboardSwipedAway },
        { until: farDown, check: caretStaysInSight }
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

    function lowest() {
        return (file.end.y + file.end.height) * body.zoom
    }

    function holdWord() {
        send(function() {
            body.hold(40 * body.zoom, motion.toView(40 * body.zoom))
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

    function tapWord() {
        Find.same(Find.named(body, "strip").shown, false, "undo strip while reading")
        Find.same(Find.named(body, "caret").visible, false, "caret while reading")
        var touch = Find.named(body, "touch")
        var word = 40 * body.zoom
        touch.press(word, word)
        touch.hold(word, word + 2 * Theme.startDragDistance)
        touch.release(word, word + 2 * Theme.startDragDistance)
        Find.same(file.moving, false, "text asked for anything by a slow swipe")
        send(function() {
            touch.press(word, word)
            touch.release(word, word)
        })
    }

    function caretStands() {
        var header = Find.named(body, "header")
        var strip = Find.named(body, "strip")
        Find.same(Find.named(body, "flick").y, header.height, "top of the text below the title")
        Find.same(strip.y >= 0 && strip.y + strip.height <= header.height, true, "undo beside the title")
        Find.same(header.leftMargin, strip.x + strip.width, "room for the title beside undo")
        var handle = Find.named(body, "caretHandle")
        var keys = Find.named(body, "keys")
        Find.same(keys.focus, true, "keyboard's focus after a tap")
        Find.same(handle.wanted, true, "caret handle after a tap")
        Find.same(keys.x, file.caret.x * body.zoom, "caret's place across")
        Find.same(keys.y, file.caret.y * body.zoom, "caret's place down")
        Find.same(Find.named(body, "strip").shown, true, "undo strip while writing")
        Find.same(motion.open, false, "gap after a tap")
        keys.typed()
        Find.same(handle.wanted, false, "caret handle while typing")
        holdWord()
        Find.same(keys.focus, false, "keyboard's focus while a word is held")
    }

    function wordHeld() {
        Find.same(file.selectedText(), "The", "held word")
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
        tools.act("copy")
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
        Find.same(tools.fonts().filter(function(font) { return font.name === file.look.font }).length, 1, "the text's own font in the list")
        send(function() { Find.named(tools, "size").clicked(null) })
    }

    function pickerShown() {
        return current !== page && !!current.choices && !pageStack.busy
    }

    function pickSize() {
        Find.same(current.title, "Size", "title of the size page")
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
        Find.same(Math.abs(motion.at - body.lowest() * body.zoom - Theme.paddingSmall) < 1, true, "gap below the word on the narrower page")
        Find.named(tools, "color").clicked(null)
    }

    function colorPageShown() {
        return current !== page && !!Find.named(current, "automatic") && !pageStack.busy
    }

    function pickAutomatic() {
        send(function() { Find.named(current, "automatic").clicked(null) })
    }

    function backOnPage() {
        return current === page && !pageStack.busy && !file.moving
    }

    function cutWord() {
        Find.same(file.look.color, "", "automatic colour")
        send(function() { tools.act("cut") })
        Find.same(Clipboard.text, "The", "text on the clipboard after cutting")
    }

    function wordIsCut() {
        Find.same(file.selecting, false, "selection after cutting")
        Find.same(motion.open, false, "gap after cutting")
        send(function() { Find.named(body, "undo").clicked(null) })
    }

    function cutIsUndone() {
        Find.same(file.canRedo, true, "redo after an undo")
        Find.same(Find.named(body, "redo").enabled, true, "redo button after an undo")
        holdWord()
    }

    function typeOverSelection() {
        Find.same(file.selectedText(), "The", "word back after an undo")
        tools.act("type")
        Find.same(motion.open, false, "gap once the keyboard is wanted")
    }

    function keyboardOverSelection() {
        Find.same(file.selecting, true, "selection under the keyboard")
        Find.same(body.writing, true, "writing over a selection")
        pull(true, 60, 200)
        Find.same(body.writing, false, "writing while a handle is held")
    }

    function gapReplacesKeyboard() {
        tools.act("type")
    }

    function keyboardSwipedAway() {
        Find.named(body, "keys").focus = false
        Find.same(body.writing, false, "writing after the keyboard was swiped away")
        Find.same(Find.named(body, "strip").shown, true, "undo strip while there is something to undo")
        page.height = 400
        send(function() { body.tap(40 * body.zoom, 1200 * body.zoom) })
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
    }

    function look() {
        if (!steps[done].until())
            return
        steps[done].check()
        done += 1
        reachedEnd = done === steps.length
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
