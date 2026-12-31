// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

EditedSheet {
    stages: [openSheet, warnWithoutChanges, warnOfChanges]

    function warnWithoutChanges() {
        if (!sheet())
            return false
        current.undrafted = true
        Find.same(current.warningDue, false, "warning without changes")
        change("1000")
        return true
    }

    function warnOfChanges() {
        var body = sheet()
        if (!body || !body.document.unsaved)
            return false
        var saving = Find.named(current, "saving")
        Find.same(current.warningDue, true, "warning with changes")
        saving.leaving = true
        Find.same(current.warningDue, false, "warning while leaving")
        saving.leaving = false
        saving.outcome = { problem: "", lost: [] }
        Find.same(current.warningDue, false, "warning while saving")
        saving.outcome = undefined
        body.document.saved("full", [])
        saving.outcome = undefined
        Find.same(current.warningDue, true, "warning after a save that failed")
        body.document.saved("", [])
        saving.outcome = undefined
        Find.same(current.warningDue, false, "warning after a save")
        reachedEnd = true
        return true
    }
}
