// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

SignedSheet {
    stages: [
        openSigned, changeAndLeave, saveOnLeaving, readLosses, backHome,
        openSigned, checkSavedAndChange, saveByMenu, failAndMeetAnotherVersion, keepAnotherVersion,
        meetLosses, saveAnyway, checkSavedAnyway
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
        Find.same(current.words(current.lost[0].kind, current.lost[0].count), "1 digital signature", "loss told")
        Find.same(current.lost.length, 1, "losses told")
        Find.same(Find.named(current, "losses").count, 1, "losses listed")
        pageStack.navigateBack()
        return true
    }

    function checkSavedAndChange() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body), "1000", "rent after saving on leaving")
        countFinished()
        settle("something lost before", [])
        Find.same(finished, 1, "times a clean save was told after one with losses")
        body.type("B3")
        Find.named(body, "field").put("2000", 4)
        Find.same(body.document.unsaved + " " + current.unsaved, "false true", "typed amount counts as unsaved")
        return true
    }

    function saveByMenu() {
        var body = sheet()
        if (!body)
            return false
        Find.same(Find.named(body, "grid").pullDownMenu.busy, false, "sign of a save before it")
        Find.named(body, "save").clicked()
        Find.same(Find.named(body, "save").enabled, false, "Save in the menu during a save")
        Find.same(Find.named(body, "grid").pullDownMenu.busy, true, "sign of a save during it")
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
        Find.same(finished, 2, "times a save was told")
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

    function meetLosses() {
        if (!sheet())
            return false
        var saving = Find.named(current, "saving")
        Find.same(saving.words("memory"), "Not saved: this document is too large to be saved on this phone", "words about a document too large to be saved")
        saving.outcome = { problem: "lossy", lost: [] }
        saving.settle()
        return true
    }

    function saveAnyway() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Lose parts of the document?", "question about losses")
        Find.same(current.text.indexOf("signed.xlsx") > 0, true, "file named in the question about losses")
        Find.same(current.acceptText + ", " + current.cancelText, "Save anyway, Cancel", "answers to the question about losses")
        current.accept()
        return true
    }

    function checkSavedAnyway() {
        var body = sheet()
        if (!body || body.document.saving)
            return false
        Find.same(body.document.unsaved, false, "unsaved after saving anyway")
        reachedEnd = true
        return true
    }
}
