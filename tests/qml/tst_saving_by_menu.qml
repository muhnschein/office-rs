// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

EditedSheet {
    property int looks

    fileName: "budget.xlsx"
    stages: [
        openSheet, changeRent, saveByMenu, lookAtTheList, checkStillListed, failAndMeetAnotherVersion, keepAnotherVersion, checkKept
    ]

    function changeRent() {
        var body = sheet()
        if (!body)
            return false
        countFinished()
        body.type("B3")
        Find.named(body, "field").put("2000", 4)
        Find.same(body.document.unsaved + " " + current.unsaved, "false true", "typed amount counts as unsaved")
        return true
    }

    function saveByMenu() {
        var body = sheet()
        if (!body)
            return false
        Find.same(Find.named(body, "pulley").pullDownMenu.busy, false, "sign of a save before it")
        Find.named(body, "save").clicked()
        Find.same(Find.named(body, "save").enabled, false, "Save in the menu during a save")
        Find.same(Find.named(body, "pulley").pullDownMenu.busy, true, "sign of a save during it")
        Find.same(current.backNavigation, false, "way back during a save")
        return true
    }

    function lookAtTheList() {
        var body = sheet()
        if (!body || body.document.saving || body.document.unsaved)
            return false
        Find.same(rent(body), "2000", "rent after a save by menu")
        Recent.checked.connect(function() { ++looks })
        Recent.check()
        return true
    }

    function checkStillListed() {
        if (looks === 0)
            return false
        Find.same(Recent.latest.fileName + " " + Recent.latest.presence, "budget.xlsx here", "newest file after a save")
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
