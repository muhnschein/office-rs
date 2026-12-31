// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import Alcedo 1.0
import OfficeTest 1.0

Window {
    id: root

    property bool reachedEnd
    property int typed
    property int lost
    property int steps
    property int told
    property var insideStep
    property int act
    readonly property var acts: [
        typeWhileTheTapIsUnderWay, compose, finish, removeAndBreak, undoTheBreak, selectTheWord,
        writeOverTheWord, composeAnotherWord, typeInsideAStep, selectWhatWasTyped, format, dragTheEnd,
        erase, pasteOver, checkThePaste, checkThePastedLines
    ]
    readonly property string firstLine: "The allotment in spring"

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

    KeyTarget {
        id: target

        x: letter.caret.x || 0
        y: letter.caret.y || 0
        width: 2
        height: letter.caret.height || 0
        focus: true
        active: true
        document: letter.number
        onTyped: root.typed += 1
        onActiveFocusChanged: root.next()
    }

    Document {
        id: letter

        path: Qt.resolvedUrl("../../documents/letter.docx").toString().replace("file://", "")
        layoutWidth: 400
        onStatusChanged: root.next()
        onWorkingChanged: root.next()
        onStepped: {
            root.steps += 1
            var inside = root.insideStep
            root.insideStep = undefined
            if (inside)
                inside()
        }
        onLostWord: {
            root.lost += 1
            keyboard.write("", "")
            root.same(keyboard.ask().enabled, true, "answer while the word is lost")
        }
    }

    function next() {
        if (letter.status === "ready" && !letter.working && target.activeFocus)
            acts[act++]()
    }

    function typeWhileTheTapIsUnderWay() {
        same(letter.writing, true, "writing in an open letter")
        same(keyboard.ask().enabled, true, "input method of an open letter")
        steps = 0
        letter.tap(1, 40)
        same(letter.moving, true, "moving after a tap")
        same(steps, 1, "times a tap is told")
        told = 0
        keyboard.write("H", "")
        same(told > 0, true, "input method told after a key")
        keyboard.write("He", "")
        same(letter.composed.length, 0, "composed areas while keys are held")
        same(typed, 2, "keys typed")
    }

    function compose() {
        same(letter.moving, false, "moving after the answer")
        same(letter.selecting, false, "selection after a tap")
        same(letter.composed.length, 1, "composed areas")
        same(target.x > letter.composed[0].x, true, "caret behind the composed word")
        same(target.height > 0, true, "caret has a height")
        same(keyboard.ask().text.indexOf(firstLine), 0, "text around the composed word")
        same(keyboard.ask().caret, 0, "caret before the composed word")
        keyboard.write("Hello", "")
    }

    function finish() {
        keyboard.write("", "Hello!")
        same(keyboard.ask().text.indexOf("Hello!" + firstLine), 0, "text the moment the word is finished")
        same(keyboard.ask().caret, 6, "caret the moment the word is finished")
        keyboard.moveCaret(2)
        same(keyboard.ask().caret, 2, "caret moved by the keyboard")
        keyboard.moveCaret(6)
    }

    function removeAndBreak() {
        same(letter.composed.length, 0, "composed areas of a finished word")
        same(keyboard.press(Qt.Key_Backspace, Qt.NoModifier, "\b"), true, "backspace taken")
        same(keyboard.press(Qt.Key_Return, Qt.NoModifier, "\r"), true, "enter taken")
        same(keyboard.press(Qt.Key_Left, Qt.NoModifier, ""), false, "arrow taken")
        same(keyboard.press(Qt.Key_Escape, Qt.NoModifier, "\x1b"), false, "escape taken")
        same(keyboard.press(Qt.Key_B, Qt.ControlModifier, "b"), false, "shortcut taken")
        same(keyboard.ask().text.indexOf(firstLine), 0, "text after the break")
        same(keyboard.ask().caret, 0, "caret after the break")
    }

    function undoTheBreak() {
        same(letter.undo() > 0, true, "undo has a number")
    }

    function selectTheWord() {
        same(keyboard.ask().text.indexOf("Hello" + firstLine), 0, "text after the undo")
        letter.holdWord(40, 40)
    }

    function writeOverTheWord() {
        same(letter.selecting, true, "selection of a held word")
        same(letter.selectedText(), "HelloThe", "word after the undo")
        same(keyboard.ask().selection, "HelloThe", "selection for the keyboard")
        same(keyboard.ask().anchor + " " + keyboard.ask().caret, "0 8", "ends of the selection")
        same(letter.marks(0, 400).length, 1, "marks of a word")
        same(letter.marks(300, 400).length, 0, "marks where nothing is selected")
        same(letter.start.x < letter.end.x, true, "start before the end")
        keyboard.press(Qt.Key_T, Qt.NoModifier, "T")
        keyboard.press(Qt.Key_O, Qt.ShiftModifier, "o")
        keyboard.write("", "\ud83c\udf31")
        same(keyboard.ask().caret, 4, "caret behind a character of two units")
    }

    function composeAnotherWord() {
        keyboard.replace(-4, 4, "To", "")
        same(lost, 1, "words lost by one that does not fit")
        keyboard.press(Qt.Key_Backspace, Qt.NoModifier, "\b")
        keyboard.replace(-2, 2, "To", "")
        same(lost, 1, "words lost by one that fits")
        same(keyboard.ask().caret, 0, "caret before the word taken up again")
    }

    function typeInsideAStep() {
        same(letter.composed.length, 1, "composed areas of a word taken up again")
        insideStep = function() {
            same(keyboard.ask().text.indexOf(" allotment"), 0, "text inside a step")
            keyboard.write("", "Two")
            same(keyboard.press(Qt.Key_S, Qt.NoModifier, "s"), true, "key inside a step")
            letter.tap(1, 40)
            keyboard.press(Qt.Key_S, Qt.NoModifier, "S")
        }
        keyboard.write("Tw", "")
    }

    function selectWhatWasTyped() {
        letter.holdWord(40, 40)
    }

    function format() {
        same(letter.selectedText(), "STwos", "word typed inside a step")
        same(letter.look.bold, false, "bold before")
        letter.format("bold", "")
        letter.format("size", 20)
        letter.format("align", "center")
        letter.format("align", "sideways")
        letter.format("size", "large")
        letter.format("smell", "")
        same(letter.styles().length > 0 && letter.styles()[0].name.length > 0, true, "styles")
    }

    function dragTheEnd() {
        same([letter.look.bold, letter.look.size, letter.look.align].join(), "true,20,center", "look")
        letter.grab(true)
        letter.drag(399, letter.end.y + 5)
        letter.letGo()
    }

    function erase() {
        same(letter.selectedText().indexOf("STwos allotment"), 0, "text up to the dragged end")
        same(letter.cut().indexOf("STwos allotment"), 0, "cut text")
    }

    function pasteOver() {
        same(letter.selecting, false, "selection after erasing")
        same(keyboard.ask().text.indexOf("allotment"), -1, "erased text")
        keyboard.moveCaret(0)
        letter.paste("One bed")
    }

    function checkThePaste() {
        same(keyboard.ask().text.indexOf("One bed"), 0, "pasted text")
        same(keyboard.ask().caret, 7, "caret behind the pasted text")
        keyboard.write("", " of peas\nTwo of leeks")
    }

    function checkThePastedLines() {
        same(keyboard.ask().text.indexOf("Two of leeks"), 0, "last line pasted by the keyboard")
        same(keyboard.ask().text.indexOf("peas"), -1, "earlier line beside the last one")
        same(keyboard.ask().caret, 12, "caret behind the pasted lines")
        reachedEnd = true
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }
}
