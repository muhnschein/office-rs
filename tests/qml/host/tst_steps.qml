// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import OfficeRs 1.0

QtObject {
    id: root

    property bool reachedEnd
    property var told: []

    property Document budget: Document {
        path: Qt.resolvedUrl("../../documents/budget.xlsx").toString().replace("file://", "")
        layoutWidth: 400
        onStatusChanged: {
            if (status !== "ready" || lastStep > 0 || working)
                return
            root.same(canUndo || canRedo, false, "history of a new document")
            root.same(changeCell(0, "B3", "1000"), 1, "number of the first step")
            root.same(working, true, "work under way after a change")
            root.same(changeCell(0, "B3", "=SUM("), 2, "number of the second step")
            root.same(undo(), 3, "number of the undo")
        }
        onAnswered: {
            root.told = root.told.concat([step + (problem ? " refused" : " done")])
            root.same(lastStep >= step, true, "view with step " + step)
            if (step === 3) {
                root.same(root.told.join(", "), "1 done, 2 refused, 3 done", "answers")
                root.same(place(0, 0, 0, 150, 45).text, "820,00 €", "rent after the undo")
                root.same(canUndo + " " + canRedo, "false true", "history after the undo")
                root.same(working, false, "work under way after the last answer")
                redo()
            } else if (step === 4) {
                root.same(place(0, 0, 0, 150, 45).text, "1\u00a0000,00 €", "rent after the redo")
                root.reachedEnd = true
            }
        }
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }
}
