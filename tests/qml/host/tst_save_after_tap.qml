// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import OfficeRs 1.0
import OfficeTest 1.0

Window {
    id: root

    property bool reachedEnd
    property string firstWord
    readonly property string path: Qt.resolvedUrl("../../documents/pictures.docx").toString().replace("file://", "")

    width: 400
    height: 400
    visible: true
    Component.onCompleted: requestActivate()

    Keyboard {
        id: keyboard
    }

    KeyTarget {
        id: target

        width: 2
        height: letter.caret.height || 0
        focus: true
        active: true
        document: letter.number
        onActiveFocusChanged: root.writeAndSave()
    }

    Document {
        id: letter

        path: root.path
        layoutWidth: 400
        onStatusChanged: root.writeAndSave()
        onSaved: {
            root.same(problem, "", "problem of the save")
            root.same(unsaved, false, "keys held back behind a tap still unsaved")
            again.path = root.path
        }
    }

    Document {
        id: again

        layoutWidth: 400
        onStatusChanged: if (status === "ready") {
            root.same(root.wordAtTheTop(again), "Leeks" + root.firstWord, "first word in the file")
            root.reachedEnd = true
        }
    }

    function writeAndSave() {
        if (letter.status !== "ready" || !target.activeFocus || firstWord)
            return
        firstWord = wordAtTheTop(letter)
        letter.tap(0, 0)
        keyboard.write("", "Leeks")
        same(letter.moving, true, "tap unanswered")
        letter.save()
        same(letter.saving, true, "saving while the tap is unanswered")
    }

    function wordAtTheTop(document) {
        var caret = document.caret
        return document.place(0, caret.x + 1, caret.y + caret.height / 2, caret.x + 1, caret.y + caret.height / 2).text
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }
}
