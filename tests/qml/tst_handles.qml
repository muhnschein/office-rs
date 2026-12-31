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
        [start, end, caret].forEach(function(handle) {
            finger.mouseClick(handle, handle.width / 2, handle.middle, Qt.LeftButton, Qt.NoModifier, -1)
        })
        finger.mouseClick(start, start.width / 2 + Theme.paddingLarge + 5, start.middle, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(heard.join(), "start 200 330,end 400 330,caret", "taps on the dots")
    }

    function checkLine(handle) {
        var dot = Find.named(handle, "dot")
        finger.mousePress(handle, handle.width / 2, handle.edge, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(dot.width, size, "dot under a finger that rests")
        finger.mouseMove(handle, handle.width / 2, handle.edge + Theme.startDragDistance + 1, -1, Qt.LeftButton)
        Find.same([handle.held, dot.width, dot.height].join(" "), "true 2 60", "dot turns into a line as high as the text")
        Find.same(Math.round(dot.mapToItem(paper, 0, 0).y), 300, "line stands beside the text")
        finger.mouseRelease(handle, 0, 0, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(dot.width + " " + dot.height, size + " " + size, "dot once the finger left")
    }

    Component.onCompleted: {
        Find.same(middle(start), "200 330", "dot in the middle of the first line")
        Find.same(middle(end), "400 330", "dot in the middle of the last line")
        checkShortWord()
        Find.same(Find.named(start, "dot").radius, size / 2, "round dot")
        Find.same(middle(caret), "300 " + (360 + size / 2), "dot below the caret, not on it")
    }

    TestEvent { id: finger }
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
            root.checkLine(start)
            root.checkLine(end)
            root.reachedEnd = true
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
            onMissed: root.heard.push("start " + Math.round(px) + " " + Math.round(py))
        }
        Handle {
            id: caret

            centred: false
            space: paper
            motion: motion
            zoom: 2
            area: Qt.rect(150, 150, 0, 30)
            onTapped: root.heard.push("caret")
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
