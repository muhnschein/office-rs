// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int stage
    property int refusals
    property string fileName
    property string reason
    readonly property string path: Qt.resolvedUrl("../documents/" + fileName).toString().replace("file://", "")
    readonly property Item page: pageStack.currentPage
    property Item body
    readonly property var stages: [holdAtOnce, toolsAtOnce, write, tapAgain, writeAgain, holdWord, checkTools]

    function answered() {
        return !body.document.working && !body.document.moving && !Find.named(body, "motion").moving
    }

    function holdAtOnce() {
        var found = page ? Find.named(page, "body") : null
        if (!found || !found.item || !found.item.document.writing)
            return false
        body = found.item
        body.document.answered.connect(function(step, problem) {
            if (problem.length > 0)
                ++window.refusals
        })
        body.hold(40 * body.zoom, 40 * body.zoom)
        body.letGo()
        return true
    }

    function toolsAtOnce() {
        if (!checkTools())
            return false
        reachedEnd = false
        body.tap(40 * body.zoom, 40 * body.zoom)
        return true
    }

    function write() {
        if (!answered())
            return false
        Find.same(body.writing, true, "writing after a tap")
        Find.same(body.warned, false, "warning before anything was refused")
        body.document.paste("x")
        return true
    }

    function tapAgain() {
        if (refusals < 1 || !answered())
            return false
        Find.same(body.warned, true, "warning after a refused change")
        Find.same(Notices._currentNotice.text, reason, "words of the warning")
        Find.same(body.writing, false, "keyboard after a refused change")
        Find.same(body.document.unsaved, false, "unsaved after a refused change")
        body.tap(40 * body.zoom, 40 * body.zoom)
        return true
    }

    function writeAgain() {
        if (!answered())
            return false
        Find.same(body.writing, true, "writing after another tap")
        Find.same(body.warned, false, "ready to warn again after another tap")
        body.document.paste("x")
        return true
    }

    function holdWord() {
        if (refusals < 2 || !answered())
            return false
        Find.same(body.writing, false, "keyboard after another refused change")
        Find.same(body.warned, true, "warning after another refused change")
        body.hold(40 * body.zoom, 40 * body.zoom)
        body.letGo()
        return true
    }

    function checkTools() {
        if (!answered() || !Find.named(body, "motion").open)
            return false
        Find.same(Find.named(body, "readingTools").visible, true, "tools for reading in a document that can't be changed")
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
