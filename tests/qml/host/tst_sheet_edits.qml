// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

QtObject {
    id: root

    property bool reachedEnd

    property Document budget: Document {
        path: Qt.resolvedUrl("../../documents/budget.xlsx").toString().replace("file://", "")
        layoutWidth: 400
        onStatusChanged: {
            if (status !== "ready" || lastStep > 0 || working)
                return
            var block = budget.block(0, "C4", "B3")
            root.same(block.name + " " + block.first + " " + block.last + " " + block.cells, "B3:C4 B3 C4 4", "block")
            root.same(block.rows + " " + block.bold + " " + block.columnWidth, "2 false 13.29", "rows, bold and width")
            root.same(block.area.width > block.area.height && block.area.x > 0, true, "place of the block")
            root.same(budget.block(0, "", "").name, undefined, "block of nothing")
            root.same(sum(0, "B3:B3"), "", "sum of one cell")
            root.same(beside(0, "B3", 1, 0) + beside(0, "B3", 0, 1) + beside(0, "A1", -1, 0), "B4C3", "cells beside")
            root.same(isLocked(0, "B3"), false, "lock of an open cell")
            root.same(decimalMark(), ",", "decimal mark")
            root.same(askResult(0, "Z1", "=6*7"), 1, "number of the first question")
        }
        onTold: {
            if (question === 1) {
                root.same(answer, "42", "result while typing")
                root.same(changeArea(0, "B3:C3", "copy", ""), 1, "number of the step")
            }
        }
        onCellsCopied: {
            root.same(step + " " + text.replace(/[ \u00a0]/g, ""), "1 820,00€\t820,00€\n", "copied fields")
            changeArea(0, "B3:C3", "clear", "")
        }
        onAnswered: {
            root.same(problem, "", "problem of step " + step)
            if (step === 1)
                return
            root.same(place(0, 0, 0, 150, 45).text, "", "rent after clearing")
            root.reachedEnd = true
        }
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }

    Component.onCompleted: {
        same(Formula.problem("=1+1") + Formula.problem("12"), "", "problem of a sound formula")
        same(Formula.problem("=1+").length > 0, true, "problem of a cut formula")
        var parts = Formula.references("=B5+Two!$C$1")
        same(parts.length, 2, "references")
        same([parts[1].start, parts[1].end, parts[1].sheet, parts[1].name, parts[1].number].join(" "), "8 12 Two C1 1", "second reference")
        var pointed = Formula.point("=1+", 3, -1, "B5")
        same(pointed.text + pointed.start + pointed.caret, "=1+B535", "cell put into a formula")
        same(Formula.point("=1+B5", 5, 3, "C6").text, "=1+C6", "next cell put into a formula")
        same(Formula.point("12", 2, -1, "B5").text, undefined, "cell put into a number")
        var sums = Formula.functions().filter(function(entry) { return entry.name === "SUM" })
        same(sums.length === 1 && sums[0].signature.length > 0, true, "SUM in the list")
    }
}
