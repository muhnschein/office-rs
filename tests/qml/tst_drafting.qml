// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

EditedSheet {
    stages: [openSheet, changeAndLeave, backHome, checkUnsaved, openSheet, checkDraft]

    function changeAndLeave() {
        var body = sheet()
        if (!body)
            return false
        if (!body.document.unsaved) {
            change("1000")
            return false
        }
        pageStack.navigateBack()
        return true
    }

    function checkUnsaved() {
        if (!Recent.latest.unsaved || !Recent.latest.picture)
            return false
        Find.same(Recent.latest.path, folder + fileName, "unsaved file on top of the list")
        return true
    }

    function checkDraft() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body) + " " + body.document.unsaved, "1000 true", "rent and unsaved in the draft")
        reachedEnd = true
        return true
    }
}
