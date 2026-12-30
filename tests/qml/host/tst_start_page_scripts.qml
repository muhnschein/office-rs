// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import "../../../qml/home/GridName.js" as GridName
import "../../../qml/home/Selection.js" as Selection

Item {
    property bool reachedEnd

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }

    function lines(name) {
        return GridName.lines(name, 12, function(text) { return text.length }).join("|")
    }

    function checkNames() {
        same(lines("Budget.xlsx"), "Budget.xlsx", "short name")
        same(lines("Club budget 2027.xlsx"), "Club budget|2027.xlsx", "name broken at a space")
        same(lines("Kassenabrechnung.xlsx"), "Kassenabrech|nung.xlsx", "name without a space")
        same(lines("A letter to all members of the club.docx"), "A letter to|all…lub.docx", "long name keeps its ending")
        same(lines("100 % #1 a<br>b.docx"), "100 % #1|a<br>b.docx", "name with odd characters")
        same(lines("Boatyard ab😀 plan.docx").indexOf("\uFFFD"), -1, "name with an emoji")
        same(lines("abcdefghijk😀.docx"), "abcdefghijk|😀.docx", "emoji at the end of a line")
        same(lines(""), "", "no name")
    }

    function flips(drag, to, selected) {
        var step = Selection.dragTo(drag, to, function(i) { return selected.indexOf(i) >= 0 })
        return { drag: step.drag, text: step.flips.join(" ") }
    }

    function checkRange() {
        var step = flips(Selection.dragStart(3, false), 3, [5])
        same(step.text, "3", "files changed by holding")
        step = flips(step.drag, 6, [5])
        same(step.text, "4 6", "files changed by dragging on, one was selected before")
        step = flips(step.drag, 4, [5])
        same(step.text, "6", "files changed by dragging back")
        step = flips(step.drag, 1, [5])
        same(step.text, "1 2 4", "files changed by dragging past the start")
        step = flips(Selection.dragStart(5, true), 5, [5])
        same(step.text, "5", "files changed by holding a selected one")
    }

    function checkScrolling() {
        same(Selection.autoScroll(500, 0, 1000, 100, 40), 0, "speed in the middle")
        same(Selection.autoScroll(50, 0, 1000, 100, 40), -20, "speed near the top")
        same(Selection.autoScroll(975, 0, 1000, 100, 40), 30, "speed near the bottom")
        same(Selection.autoScroll(2000, 0, 1000, 100, 40), 40, "speed past the bottom")
    }

    Component.onCompleted: {
        checkNames()
        checkRange()
        checkScrolling()
        reachedEnd = true
    }
}
