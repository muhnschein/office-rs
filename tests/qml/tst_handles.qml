// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import QtTest 1.0
import Sailfish.Silica 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var heard: []
    readonly property real size: Math.round(Theme.iconSizeSmall / 4) * 2

    function middle(handle) {
        var dot = Find.named(handle, "dot")
        var at = dot.mapToItem(paper, dot.width / 2, dot.height / 2)
        return Math.round(at.x) + " " + Math.round(at.y)
    }

    function at(handle, x) {
        return handle.reaches(handle.mapFromItem(paper, x, 0).x, handle.mapFromItem(paper, 0, 330).y)
    }

    function checkShortWord() {
        Find.same([at(start, 180), at(start, 200 + Theme.paddingLarge), at(start, 201 + Theme.paddingLarge)].join(" "), "true true false", "start of a long line reaches a little into it")
        Find.same([at(end, 420), at(end, 400 - Theme.paddingLarge), at(end, 399 - Theme.paddingLarge)].join(" "), "true true false", "end of a long line reaches a little into it")
        start.area = Qt.rect(195, 150, 0, 30)
        Find.same([at(start, 394), at(end, 394), at(start, 396), at(end, 396)].join(" "), "true false false true", "ends of a short word share it")
        start.area = Qt.rect(205, 150, 0, 30)
        Find.same([at(start, 404), at(start, 406), at(end, 404), at(end, 406)].join(" "), "false true true false", "ends of a word that runs to the left")
        start.area = Qt.rect(100, 150, 0, 30)
    }

    function checkShortPress() {
        start.area = Qt.rect(195, 150, 0, 30)
        finger.mousePress(start, start.width / 2, start.middle, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(start.pressed + " " + end.pressed, "true false", "press on the first dot of a short word")
        finger.mouseRelease(start, 0, 0, Qt.LeftButton, Qt.NoModifier, -1)
        finger.mousePress(end, end.width / 2, end.middle, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(start.pressed + " " + end.pressed, "false true", "press on the last dot of a short word")
        finger.mouseRelease(end, 0, 0, Qt.LeftButton, Qt.NoModifier, -1)
        start.area = Qt.rect(100, 150, 0, 30)
    }

    function checkTaps() {
        caret.area = Qt.rect(150, 150, 0, 30)
        finger.mouseClick(start, start.width / 2 + Theme.paddingLarge + 5, start.middle, Qt.LeftButton, Qt.NoModifier, -1)
        finger.mouseClick(start, start.width / 2, start.middle, Qt.LeftButton, Qt.NoModifier, -1)
        finger.mouseClick(caret, caret.width / 2, caret.middle, Qt.LeftButton, Qt.NoModifier, -1)
        finger.mouseClick(caret, caret.width / 2 + Theme.paddingMedium + 1, caret.middle, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(heard.join(), "start 200 330,caret,caret " + (301 + Theme.paddingMedium) + " 330", "taps near the markers")
        heard = []
        caret.take(caret.width / 2, caret.middle)
        caret.stay(caret.width / 2, caret.middle)
        caret.move(caret.width / 2 + 1, caret.middle)
        caret.move(caret.width / 2 + Theme.startDragDistance, caret.middle)
        Find.same(heard.join() + " " + caret.held, "stayed 300 330,stretched " + (300 + Theme.startDragDistance) + " false", "finger that stays on the caret, then moves")
        caret.kept = false
        start.take(start.width / 2, start.middle)
        start.stay(start.width / 2, start.middle)
        Find.same(start.kept, false, "finger that stays on a marker")
        heard = []
        start.eager = true
        finger.mouseClick(start, start.width / 2, start.middle, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(heard.join(), "taken start", "a tap on a marker of held words leaves them held")
        start.eager = false
    }

    function checkTouch() {
        function at(x, y) { return start.isNear(start.width / 2 + x, start.edge + y) }
        var half = Theme.itemSizeExtraSmall / 2
        Find.same([at(0, 1), at(half - 1, 1), at(half, 1), at(-half, 1), at(0, -1), at(0, start.length - 1)].join(), "true,true,false,false,false,true", "place around a marker that takes it at once")
        Find.same(at(0, Theme.itemSizeExtraSmall - 1) + " " + at(0, Theme.itemSizeExtraSmall), "true false", "place below a low line that takes its marker")
    }

    function hold(handle) {
        finger.mousePress(handle, handle.width / 2, handle.edge, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(handle.held, false, "marker of cells under a finger that rests")
        finger.mouseMove(handle, handle.width / 2, handle.edge + Theme.startDragDistance + 1, -1, Qt.LeftButton)
        Find.same(handle.held, true, "marker under a finger that moves")
    }

    function isLine(handle) {
        var dot = Find.named(handle, "dot")
        if (dot.width !== 2 || dot.height !== 60)
            return false
        Find.same(dot.radius, 0, "corners of the line")
        Find.same(Math.round(dot.mapToItem(paper, 0, 0).y), 300, "line stands beside the text")
        finger.mouseRelease(handle, 0, 0, Qt.LeftButton, Qt.NoModifier, -1)
        return true
    }

    function isDot(handle) {
        var dot = Find.named(handle, "dot")
        return dot.width === size && dot.height === size && dot.radius === size / 2
    }

    function checkArrival() {
        var first = Find.named(start, "dot"), last = Find.named(end, "dot")
        start.appear()
        end.appear()
        Find.same(first.slide + " " + last.slide, -Theme.itemSizeExtraLarge + " " + Theme.itemSizeExtraLarge, "sides the markers come from")
        Find.same(first.opacity + " " + last.opacity, "0 0", "markers fade in")
    }

    function hasArrived() {
        var dots = [Find.named(start, "dot"), Find.named(end, "dot")]
        return dots.every(function(dot) { return dot.slide === 0 && dot.opacity === 1 })
    }

    function checkBlinking() {
        var mark = shownCaret.resources[0]
        mark.triggered()
        Find.same(shownCaret.opacity, 0, "caret between two blinks")
        mark.triggered()
        Find.same(shownCaret.opacity, 1, "caret after the next one")
        mark.triggered()
        shownCaret.place = Qt.rect(5, 5, 0, 30)
        Find.same(shownCaret.opacity, 1, "caret that just moved")
        mark.triggered()
        shownCaret.blinks = false
        Find.same(shownCaret.opacity + " " + mark.running, "1 false", "caret beside open tools")
    }

    function checkInk() {
        var colors = ["", "#000000", "#1f4e79", "#ff8800", "#ffffff", "#eef3ff"].map(function(color) {
            ink.text = color
            return Qt.colorEqual(ink.color, Theme.lightPrimaryColor) ? "light" : Qt.colorEqual(ink.color, Theme.darkPrimaryColor) ? "dark" : "?"
        })
        Find.same(colors.join(), "dark,dark,dark,dark,light,light", "colours of the markers beside text of some colours")
        Find.same(ink.wash.a.toFixed(2), "0.30", "strength of the colour over held words")
    }

    Component.onCompleted: {
        Find.same(middle(start), "200 330", "dot in the middle of the first line")
        Find.same(middle(end), "400 330", "dot in the middle of the last line")
        checkShortWord()
        Find.same(Find.named(start, "dot").radius, size / 2, "round dot")
        Find.same(Find.named(caret, "dot").visible, false, "dot at a bare caret")
        Find.same([caret.isOn(caret.width / 2, 0), caret.isOn(caret.width / 2, 60 + Theme.paddingMedium), caret.isOn(caret.width / 2, 61 + Theme.paddingMedium)].join(), "true,true,false", "place around a bare caret that opens its tools")
        checkTouch()
        checkInk()
        checkBlinking()
    }

    TestEvent { id: finger }
    Ink { id: ink }
    Caret {
        id: shownCaret

        place: Qt.rect(0, 0, 0, 30)
        blinks: true
    }
    Timer {
        interval: 5
        repeat: true
        running: !root.reachedEnd
        onTriggered: {
            finger.mousePress(start, start.width / 2, start.edge, Qt.LeftButton, Qt.NoModifier, -1)
            var arrived = start.pressed
            finger.mouseRelease(start, 0, 0, Qt.LeftButton, Qt.NoModifier, -1)
            if (!arrived)
                return
            root.checkShortPress()
            root.heard = []
            root.checkTaps()
            root.hold(start)
            running = false
            root.state = "start line"
        }
    }
    Timer {
        interval: 10
        repeat: true
        running: root.state !== "" && !root.reachedEnd
        onTriggered: {
            if (root.state === "start line" && root.isLine(start)) {
                root.state = "start dot"
            } else if (root.state === "start dot" && root.isDot(start)) {
                root.hold(end)
                root.state = "end line"
            } else if (root.state === "end line" && root.isLine(end)) {
                root.state = "end dot"
            } else if (root.state === "end dot" && root.isDot(end)) {
                root.checkArrival()
                root.state = "arriving"
            } else if (root.state === "arriving") {
                root.reachedEnd = root.hasArrived()
            }
        }
    }
    Window {
        width: 540
        height: 960

        Item {
            id: paper

            anchors.fill: parent
        }
        Item {
            id: motion

            function toView(y) { return y }
            function toPaper(y) { return y }
        }
        Handle {
            id: start

            above: true
            space: paper
            motion: motion
            zoom: 2
            area: Qt.rect(100, 150, 0, 30)
            other: end.area
            onTaken: root.heard.push("taken start")
            onMissed: root.heard.push("start " + Math.round(px) + " " + Math.round(py))
        }
        Handle {
            id: caret

            bare: true
            space: paper
            motion: motion
            zoom: 2
            area: Qt.rect(150, 150, 0, 30)
            onTapped: root.heard.push("caret")
            onStayed: root.heard.push("stayed " + Math.round(px) + " " + Math.round(py))
            onStretched: root.heard.push("stretched " + Math.round(px))
            onMissed: root.heard.push("caret " + Math.round(px) + " " + Math.round(py))
        }
        Handle {
            id: end

            space: paper
            motion: motion
            zoom: 2
            area: Qt.rect(200, 150, 0, 30)
            other: start.area
            onMissed: root.heard.push("end " + Math.round(px) + " " + Math.round(py))
        }
    }
}
