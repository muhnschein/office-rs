// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "find.js" as Find

SignedSheet {
    stages: [
        openSigned, changeAndLeave, backHome, checkListed,
        openSigned, checkDraftAndLeave, saveOnLeaving, keepSignature, leaveUnsaved, saveOnLeaving, loseSignature, backHome,
        openSigned, checkSavedAndChange, saveByMenu, failAndMeetAnotherVersion, keepAnotherVersion, checkKept
    ]

    function changeAndLeave() {
        var body = sheet()
        if (!body)
            return false
        if (!body.document.unsaved) {
            Find.same(rent(body), "820", "rent before the change")
            Find.same(Find.named(body, "save").enabled, false, "Save in the menu without a change")
            Find.same(Find.named(body, "grid").boundsBehavior, Flickable.DragOverBounds, "menu can be pulled out of a sheet")
            change("1000")
            return false
        }
        Find.same(rent(body), "1000", "rent after the change")
        Find.same(Find.named(body, "save").enabled, true, "Save in the menu after a change")
        pageStack.navigateBack()
        return true
    }

    function checkListed() {
        if (!Recent.latest.unsaved)
            return false
        Find.same(Recent.latest.path, signed, "unsaved file on top of the list")
        return true
    }

    function checkDraftAndLeave() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body), "1000", "rent in the draft")
        Find.same(body.document.unsaved, true, "a draft counts as unsaved")
        change("1001")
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
        Find.same(Find.named(current, "explanation").text, "Kirjo can't keep everything in signed.xlsx. The saved file would no longer have:", "words about losses")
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
        Find.same(rent(body) + " " + body.document.unsaved, "1001 true", "rent and unsaved after keeping the signature")
        leaveWithoutDraft(body)
        return true
    }

    function checkSavedAndChange() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body), "1001", "rent after saving on leaving")
        Find.same(Recent.latest.unsaved, false, "a saved file is listed as unsaved")
        countFinished()
        change("2000")
        return true
    }

    function saveByMenu() {
        var body = sheet()
        if (!body || !body.document.unsaved)
            return false
        Find.named(body, "save").clicked()
        Find.same(current.backNavigation, false, "way back during a save")
        return true
    }

    function failAndMeetAnotherVersion() {
        var body = sheet()
        if (!body || body.document.saving)
            return false
        var saving = Find.named(current, "saving")
        if (body.document.unsaved || saving.outcome)
            return false
        Find.same(current.backNavigation, true, "way back after a save")
        Find.same(finished, 1, "times a save was told")
        Find.same(Notices._currentNotice.text, "Saved", "words after a save")
        change("3000")
        saving.leaving = true
        Find.same(current.shown, false, "sheet in sight while leaving")
        saving.outcome = { problem: "full", lost: [] }
        saving.settle()
        Find.same(current.shown, true, "sheet back in sight after a failed save")
        saving.outcome = { problem: "changed", lost: [] }
        saving.settle()
        return true
    }

    function keepAnotherVersion() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Replace the file?", "question about a changed file")
        current.reject()
        return true
    }

    function checkKept() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body), "3000", "rent after keeping another version")
        reachedEnd = true
        return true
    }
}
