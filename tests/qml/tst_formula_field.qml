// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var heard: []
    readonly property var line: Find.named(field, "line")

    function now() {
        var text = field.text + "|" + field.caret + "|" + heard.join(" ")
        heard = []
        return text
    }

    function pressed(keys) {
        keys.forEach(field.press)
        return now()
    }

    function checkTyping() {
        field.begin("12", false)
        Find.same(now(), "12|2|", "text at the start")
        Find.same(pressed(["3", "delete", "delete"]), "1|1|edited edited edited", "keys at the end of the text")
        field.begin("12", true)
        Find.same(now(), "12|2|", "selected text at the start")
        Find.same(line.selectedText + Qt.colorEqual(line.cursorColor, "transparent"), "12true", "marks that would cover the selected text")
        Find.same(line._editor.persistentSelection, true, "selection that outlives the focus")
        line.select(0, 1)
        Find.same(Qt.colorEqual(line.cursorColor, Theme.primaryColor), true, "marks around a part of the text")
        line.selectAll()
        Find.same(Qt.colorEqual(line.cursorColor, Theme.primaryColor), true, "marks around the whole text once they were moved")
        Find.same(pressed(["7"]), "7|1|edited", "key over the selected text")
        field.begin("12", true)
        Find.same(pressed(["delete"]), "|0|edited", "selected text deleted")
        Find.same(pressed(["delete"]), "|0|", "nothing deleted")
        field.begin("", true)
        Find.same(Qt.colorEqual(line.cursorColor, Theme.primaryColor), true, "caret in an empty cell")
        field.begin("a\ud83d\ude00", false)
        Find.same(pressed(["delete"]), "a|1|edited", "one sign of two units deleted")
        Find.same(pressed(["enter"]), "a|1|accepted", "enter")
        Find.named(field, "close").clicked(null)
        Find.same(now(), "a|1|cancelled", "close cross")
    }

    function checkDecimal() {
        field.decimal = ","
        field.begin("1", false)
        Find.same(pressed(["decimal", "5"]), "1,5|3|edited edited", "decimal key in a number")
        field.begin("=1", false)
        Find.same(pressed(["decimal", "5", ","]), "=1.5,|5|edited edited edited", "decimal key and comma in a formula")
        field.begin("=1", true)
        Find.same(pressed(["decimal"]), ",|1|edited", "decimal key over a selected formula")
    }

    function checkWords() {
        field.begin("", false)
        field.word("SUM")
        Find.same(now(), "=SUM(|5|edited", "function in an empty field")
        field.word("IF")
        Find.same(now(), "=SUM(IF(|8|edited", "function in a function")
        field.begin("12", true)
        field.word("IF")
        Find.same(now(), "=IF(|4|edited", "function over the selected text")
        field.put("=IF(B5+1", 6)
        Find.same(now(), "=IF(B5+1|6|edited", "text put with a caret")
        field.put("=IF(B5+1", 2)
        Find.same(now(), "=IF(B5+1|2|", "caret put alone")
    }

    function colours() {
        return line.parts.map(function(part) { return part.text + ":" + field.hues.indexOf(part.color) }).join(" ")
    }

    function checkColours() {
        field.begin("=A1&\"<b>  &\"+B2:C3", false)
        field.references = [{ start: 13, end: 18, number: 5 }, { start: 1, end: 3, number: 0 }]
        Find.same(colours(), "=:-1 A1:0 &\"<b>  &\"+:-1 B2:C3:1", "coloured parts")
        Find.same(Qt.colorEqual(line.color, "transparent"), true, "text of the input out of sight")
        var painted = Find.named(line, "colours").children
        var last = painted[3]
        Find.same(last.text, "B2:C3", "last painted part")
        Find.same(Qt.colorEqual(last.color, field.hues[1]), true, "colour of the last part")
        Find.same(Math.abs(last.x + last.implicitWidth - line._editor.contentWidth) < 1, true, "painted text as wide as the input's")
        field.begin("=A1", false)
        Find.same(colours(), "=:-1 A1:0", "coloured parts with a reference past the end")
        field.references = []
        Find.same(line.parts.length, 0, "coloured parts without references")
        Find.same(Qt.colorEqual(line.color, Theme.primaryColor), true, "text of the input in sight")
        field.begin("=\"\u05d0\"&A1", false)
        field.references = [{ start: 5, end: 7, number: 0 }]
        Find.same(line.parts.length, 0, "coloured parts of right-to-left text")
    }

    function checkProblem() {
        var row = field.height
        Find.same(row, Theme.itemSizeMedium, "height of the row")
        field.problem = "This formula has no closing bracket. Put one after the last value, or remove the function."
        var trouble = Find.named(field, "trouble")
        Find.same(trouble.lineCount > 1 && !trouble.truncated, true, "whole problem shown")
        Find.same(field.height >= row + trouble.height, true, "field grows for the problem")
        field.problem = ""
        Find.same(field.height, row, "height without a problem")
    }

    width: 540
    height: 960
    Component.onCompleted: {
        checkTyping()
        checkDecimal()
        checkWords()
        checkColours()
        checkProblem()
        field.letters = true
        field.begin("12", true)
        line.deselect()
    }

    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: {
            if (line.selectedText !== "12")
                return
            Find.same(Qt.colorEqual(line.cursorColor, "transparent"), true, "marks around the text selected again for the keyboard")
            root.reachedEnd = true
        }
    }

    FormulaField {
        id: field

        width: root.width
        height: implicitHeight
        place: "D5"
        result: "282.00"
        onEdited: root.heard.push("edited")
        onAccepted: root.heard.push("accepted")
        onCancelled: root.heard.push("cancelled")
    }
}
