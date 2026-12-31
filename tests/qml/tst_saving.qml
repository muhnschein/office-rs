// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

EditedSheet {
    stages: [
        openSheet, changeAndLeave, saveOnLeaving, keepSignature, leaveUnsaved, saveOnLeaving, loseSignature, backHome, checkListed,
        openSheet, checkSaved
    ]

    function changeAndLeave() {
        var body = sheet()
        if (!body)
            return false
        if (!body.document.unsaved) {
            Find.same(rent(body), "820", "rent before the change")
            Find.same(Find.named(body, "save").enabled, false, "Save in the menu without a change")
            Find.same(Find.named(body, "pulley").boundsBehavior, Flickable.DragOverBounds, "menu can be pulled out of a sheet")
            Find.same(Find.named(body, "grid").boundsBehavior, Flickable.StopAtBounds, "grid leaves the pull to the menu")
            change("1000")
            return false
        }
        Find.same(rent(body), "1000", "rent after the change")
        Find.same(Find.named(body, "save").enabled, true, "Save in the menu after a change")
        leaveWithoutDraft(body)
        return true
    }

    function saveOnLeaving() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Save changes?", "question on leaving")
        Find.same(current.text, "signed.xlsx has changes that are not saved yet.", "words of the question")
        Find.same([current.cancelText, current.acceptText, current.otherText].join(", "), "Cancel, Save, Discard changes", "answers to the question")
        current.accept()
        return true
    }

    function readLosses() {
        if (current.lost === undefined)
            return false
        Find.same(Find.named(current, "explanation").text, "Alcedo can't keep everything in signed.xlsx. The saved file would no longer have:", "words about losses")
        Find.same(Find.named(current, "header").title, "Lose parts of the document?", "question about losses")
        Find.same(Find.named(current, "header").acceptText + ", " + Find.named(current, "header").cancelText, "Save anyway, Cancel", "answers to the question about losses")
        Find.same(current.words(current.lost[0].kind, current.lost[0].count), "1 digital signature", "loss asked about")
        Find.same(current.lost.length, 1, "losses asked about")
        Find.same(Find.named(current, "losses").count, 1, "losses listed")
        return true
    }

    function keepSignature() {
        if (!readLosses())
            return false
        current.reject()
        return true
    }

    function loseSignature() {
        if (!readLosses())
            return false
        current.accept()
        return true
    }

    function leaveUnsaved() {
        var body = sheet()
        if (!body)
            return false
        Find.same(current.shown, true, "sheet back in sight after keeping the signature")
        Find.same(rent(body) + " " + body.document.unsaved, "1000 true", "rent and unsaved after keeping the signature")
        leaveWithoutDraft(body)
        return true
    }

    function checkListed() {
        if (Recent.latest.presence !== "here" || !Recent.latest.picture)
            return false
        Find.same(Recent.latest.fileName + " " + Recent.latest.unsaved, "signed.xlsx false", "newest file after saving on leaving")
        return true
    }

    function checkSaved() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body), "1000", "rent after saving on leaving")
        reachedEnd = true
        return true
    }
}
