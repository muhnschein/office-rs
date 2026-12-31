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
    readonly property real size: Math.round(Theme.iconSizeSmall / 4) * 2

    function middle(handle) {
        var dot = Find.named(handle, "dot")
        var at = dot.mapToItem(paper, dot.width / 2, dot.height / 2)
        return Math.round(at.x) + " " + Math.round(at.y)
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
        Find.same(Find.named(start, "dot").radius, size / 2, "round dot")
        Find.same(middle(caret), "300 360", "dot below the caret, not on it")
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
        }
        Handle {
            id: caret

            centred: false
            space: paper
            motion: motion
            zoom: 2
            area: Qt.rect(150, 150, 0, 30)
        }
        Handle {
            id: end

            space: paper
            motion: motion
            zoom: 2
            area: Qt.rect(200, 150, 0, 30)
        }
    }
}
