// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import "find.js" as Find

HandedOverFile {
    fileName: "signed.xlsx"
    stages: [openSheet, change, openWhileSaving, cancel, end]

    function openWhileSaving() {
        current.saveAndLeave()
        Find.same(body(fileName).document.saving, true, "save running when the other file arrives")
        openLetter()
        return true
    }

    function end() {
        reachedEnd = true
        return true
    }
}
