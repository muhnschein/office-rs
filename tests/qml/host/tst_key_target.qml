// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import OfficeRs 1.0
import OfficeTest 1.0

Window {
    id: root

    property bool reachedEnd
    property int told
    property var passed: []

    width: 400
    height: 400
    visible: true

    Component.onCompleted: {
        Qt.inputMethod.cursorRectangleChanged.connect(function() { root.told += 1 })
        requestActivate()
    }

    Keyboard {
        id: keyboard
    }

    Item {
        Keys.onPressed: {
            root.passed = root.passed.concat([event.key])
            event.accepted = true
        }

        KeyTarget {
            id: target

            x: 30
            y: 50
            width: 2
            height: 20
            focus: true
            onActiveFocusChanged: if (activeFocus) root.check()
            onTyped: console.error("FAILED: typed without a document")
        }
    }

    function check() {
        same(keyboard.ask().enabled, false, "input method before the target is active")
        told = 0
        target.active = true
        same(told > 0, true, "input method told of an active target")
        var answers = keyboard.ask()
        same(answers.enabled, true, "input method of an active target")
        same(answers.hints, Qt.ImhMultiLine, "hints")
        same(answers.place, Qt.rect(0, 0, 2, 20), "place of the caret")
        same(answers.text + answers.caret + answers.anchor + answers.selection, "00", "text without a document")
        checkMoves()
        keyboard.write("a", "b")
        keyboard.press(Qt.Key_A, Qt.NoModifier, "a")
        keyboard.press(Qt.Key_Backspace, Qt.NoModifier, "\b")
        same(passed.join(), [Qt.Key_A, Qt.Key_Backspace].join(), "keys left to others without a document")
        target.active = false
        same(keyboard.ask().enabled, false, "input method of a target that is not active any more")
        reachedEnd = true
    }

    function checkMoves() {
        var moves = { x: 60, y: 80, width: 3, height: 25 }
        for (var name in moves) {
            told = 0
            target[name] = moves[name]
            same(told > 0, true, "input method told of a new " + name)
        }
        same(Qt.inputMethod.cursorRectangle, Qt.rect(60, 80, 3, 25), "place of the caret in the window")
        told = 0
        target.refresh()
        same(told, 1, "times the input method is told by a refresh")
    }

    function same(found, wanted, what) {
        if (String(found) !== String(wanted))
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }
}
