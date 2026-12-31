// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import "find.js" as Find

HandedOverFile {
    fileName: "signed.xlsx"
    stages: [openSheet, change, openWhileSaving, keepAsking, cancel, end]

    function openWhileSaving() {
        current.saveAndLeave()
        Find.same(body(fileName).document.saving, true, "save running when the other file arrives")
        openLetter()
        return true
    }

    function keepAsking() {
        if (current.lost === undefined || window.saving !== current)
            return false
        Find.same(window.waiting !== "", true, "other file waits for the answer about the losses")
        current.reject()
        return true
    }

    function end() {
        reachedEnd = true
        return true
    }
}
