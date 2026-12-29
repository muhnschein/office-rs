// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var pageStack: ({ panelSize: 0 })
    property var steps: [typing, pointing, mistakes, nextCell, selecting, dragging, colouring, inserting, undoing, leaving]
    readonly property var page: loader.item
    readonly property var body: page && page.ready ? Find.named(page, "body").item : null
    readonly property var field: body ? Find.named(body, "field") : null
    readonly property var pad: body ? Find.named(body, "pad") : null
    readonly property var motion: body ? Find.named(body, "motion") : null
    readonly property var strip: body ? Find.named(body, "strip") : null
    readonly property var file: body ? body.document : null

    function middle(name) {
        var area = file.block(0, name, name).area
        return { x: (area.x + area.width / 2) * body.zoom, y: motion.toView((area.y + area.height / 2) * body.zoom) }
    }

    function tap(name) {
        var at = middle(name)
        body.tap(at.x, at.y)
    }

    function hold(name) {
        var at = middle(name)
        body.hold(at.x, at.y)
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
        Find.same(body.headRoom, strip.height, "room for undo while typing")
        Find.same(field.text, "820", "what the cell holds")
        pad.key("1")
        pad.key("0")
        Find.same(field.text, "10", "digits typed over the old number")
        body.accept()
        Find.same(field.place, "B4", "cell after enter")
        Find.same(file.working, true, "change on its way")
    }

    function pointing() {
        if (file.working)
            return false
        Find.same(shows("B3").input, "10", "typed number")
        tap("B9")
        pad.key("=")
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
        Find.same(body.settle(), true, "sound formula")
        Find.same(file.working, true, "formula on its way")
        body.drop()
    }

    function mistakes() {
        if (file.working)
            return false
        Find.same(shows("B9").input, "=C3+B3", "formula in its cell")
        var before = file.lastStep
        tap("B9")
        pad.word("SUM")
        Find.same(field.text, "=SUM(", "function put in")
        body.accept()
        Find.same(field.place, "B9", "cell after a formula with a mistake")
        Find.same(field.problem.length > 0, true, "mistake is told")
        hold("C3")
        Find.same(body.typing, true, "still typing after holding another cell")
        field.cancelled()
        Find.same(body.mode + pad.open, "false", "typing after the cross")
        Find.same(file.working, false, "nothing sent for a mistake")
        Find.same(file.lastStep, before, "last step after a mistake")
    }

    function nextCell() {
        motion.arrive()
        tap("B3")
        motion.arrive()
        var at = motion.at - body.document.block(0, "B3", "B3").area.height * body.zoom
        body.accept()
        Find.same(motion.moving, false, "gap opens anew for the next row")
        Find.same(Math.round(motion.at - at) > 0, true, "gap below the next row")
        Find.same(file.working, false, "nothing sent for an unchanged cell")
        body.drop()
    }

    function selecting() {
        motion.arrive()
        hold("B3")
        Find.same(body.block.name + " " + Find.named(body, "tools").wanted, "B3 true", "selected cell and its tools")
        Find.same(pad.open, false, "pad while cells are selected")
        motion.arrive()
    }

    function dragging() {
        var handle = Find.named(body, "endHandle")
        handle.grabbed()
        var to = middle("C5")
        handle.movedTo(to.x, to.y)
        Find.same(body.block.name, "B3:C5", "cells after dragging the lower handle")
        Find.same(Find.named(body, "summary").cells, 6, "number of cells")
        handle = Find.named(body, "startHandle")
        handle.grabbed()
        to = middle("C4")
        handle.movedTo(to.x, to.y)
        Find.same(body.block.name, "C4:C5", "cells after dragging the upper handle")
        body.pull = 0
        body.openTools()
    }

    function colouring() {
        Find.named(body, "tools").tool("colour", "#FFF0A6")
        Find.same(body.selecting, true, "selection after a colour")
        Find.same(body.blocked, false, "taps held back by a colour")
    }

    function inserting() {
        if (file.working)
            return false
        Find.named(body, "tools").tool("insertRows", "")
        Find.same(body.blocked + " " + body.mode, "true ", "taps held back while rows move")
        tap("B3")
        Find.same(body.mode, "", "typing while rows move")
    }

    function undoing() {
        if (body.blocked)
            return false
        Find.same(shows("B9").input, "18.75", "cell after two rows were put above it")
        Find.same(shows("B11").input, "=C3+B3", "formula moved down")
        motion.arrive()
        tap("B3")
        strip.undo()
        Find.same(body.blocked, true, "taps held back by undo")
    }

    function leaving() {
        if (body.blocked)
            return false
        Find.same(shows("B9").input, "=C3+B3", "formula after undo")
        Find.same(file.canRedo, true, "redo after undo")
    }

    Loader {
        id: loader

        Component.onCompleted: setSource("../../qml/pages/DocumentPage.qml", {
            width: 540, height: 960, fileName: "budget.xlsx",
            path: Qt.resolvedUrl("../documents/budget.xlsx").toString().replace("file://", "")
        })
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
