// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

QtObject {
    id: root

    property bool reachedEnd
    property int rounds
    property var told: []
    readonly property string folder: Qt.resolvedUrl("../../documents/").toString().replace("file://", "")

    property Document signed: Document {
        path: root.folder + "signed.xlsx"
        layoutWidth: 400
        onStatusChanged: {
            if (status !== "ready" || lastStep > 0 || working)
                return
            root.same(unsaved || saving, false, "new document unsaved or saving")
            changeCell(0, "B3", "1000")
            root.same(unsaved, true, "unsaved right after a change")
            save()
            root.same(saving, true, "saving after save()")
            save()
            changeCell(0, "B3", "2000")
        }
        onSaved: {
            ++root.rounds
            root.same(problem, ["lossy", "", "changed", "lossy", ""][root.rounds - 1], "problem of save " + root.rounds)
            if (root.rounds > 2) {
                root.reachedEnd = root.rounds === 5
                if (!root.reachedEnd)
                    saveOver()
                return
            }
            root.same(saving, false, "saving after save " + root.rounds)
            if (root.rounds === 1) {
                root.same(lost.length + " " + lost[0].kind + " " + lost[0].count, "1 signatures 1", "losses asked about")
                root.same(place(0, 0, 0, 150, 45).text, "2\u00a0000,00 €", "rent typed during the save")
                saveOver()
                changeCell(0, "B3", "2500")
            } else {
                root.same(lost.length, 0, "losses of a save that was agreed to")
                root.same(unsaved, true, "change made during the save still unsaved")
                root.closed.path = root.folder + "closed.xlsx"
            }
        }
        onAnswered: root.told = root.told.concat([step])
    }
    property Document closed: Document {
        layoutWidth: 400
        onStatusChanged: if (status === "ready" && !saving) {
            changeCell(0, "B3", "1000")
            save()
        }
        onSaved: {
            root.same(problem + lost.length, "read-only0", "problem of a file closed to writing")
            root.same(unsaved + " " + saving, "true false", "unsaved and saving after a failed save")
            root.again.path = root.signed.path
        }
    }
    property Document again: Document {
        layoutWidth: 400
        onStatusChanged: if (status === "ready" && lastStep === 0 && !working) {
            root.same(place(0, 0, 0, 150, 45).text, "2\u00a0000,00 €", "rent in the file")
            root.same(root.told.join(), "1,2,3", "answered steps")
            root.same(root.rounds, 2, "saves, one of three asked for during another")
            changeCell(0, "B3", "3000")
            save()
        }
        onSaved: {
            root.same(problem, "", "problem of a save by another document")
            root.signed.save()
        }
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }
}
