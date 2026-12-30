// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int stage
    property int refusals
    property int asked
    property int lookingAt
    readonly property string path: Qt.resolvedUrl("../documents/talk.ppt").toString().replace("file://", "")
    readonly property string reason: "Kirjo can only change presentations saved as pptx"
    readonly property Item page: pageStack.currentPage
    property Item body
    readonly property var stages: [open, findWord, startTyping, write, checkWriting, checkTool]

    function answered() {
        return !body.document.working && !body.document.moving && !Find.named(body, "motion").moving
    }

    function open() {
        var found = page ? Find.named(page, "body") : null
        if (!found || !found.item || !found.item.document.revision)
            return false
        body = found.item
        body.document.answered.connect(function(step, problem) {
            if (problem === "other format")
                ++window.refusals
        })
        body.hold(150, 10)
        return true
    }

    function findWord() {
        if (!answered())
            return false
        if (body.selecting)
            return true
        lookingAt += 10
        Find.same(lookingAt < body.slideHeight, true, "word to hold on the first slide")
        body.hold(150, lookingAt)
        return false
    }

    function startTyping() {
        if (!answered() || !Find.named(body, "motion").open)
            return false
        Find.same(refusals, 0, "refusals before anything was changed")
        body.toggleTools()
        return true
    }

    function write() {
        if (!answered() || !body.writing)
            return false
        body.document.paste("x")
        body.document.paste("y")
        return true
    }

    function checkWriting() {
        if (refusals < 2 || !answered())
            return false
        Find.same(Notices._currentNotice.text, reason, "words of the warning")
        Find.same(body.writing, false, "keyboard after a refused change")
        Find.same(body.document.unsaved, false, "unsaved after a refused change")
        Find.same(body.held, 0, "slide still held after a refused change")
        Find.same(body.warned, true, "warning after a refused change")
        Find.named(body, "tools").change("new", "", page)
        Find.same(body.warned, false, "ready to warn again after a tool")
        return true
    }

    function checkTool() {
        if (refusals < 3 || !answered())
            return false
        Find.same(body.warned, true, "warning after a refused tool")
        Find.same(body.count, 2, "slides after a refused tool")
        reachedEnd = true
        return true
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/DocumentPage.qml")
    Component.onCompleted: {
        page.width = 540
        page.height = 960
        page.path = path
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (window.stages[window.stage]())
                ++window.stage
        }
    }
}
