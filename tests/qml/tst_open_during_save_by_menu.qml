// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import "find.js" as Find

HandedOverFile {
    id: root

    fileName: "budget.xlsx"
    stages: [openSheet, change, openWhileSaving, letterOpens, openSheet, checkSaved, keepFailed]

    function openWhileSaving() {
        body(fileName).document.save()
        openLetter()
        Find.same(current.fileName + " " + current.saving, "budget.xlsx true", "page and save while the other file waits")
        return true
    }

    function checkSaved() {
        if (!body(fileName))
            return false
        Find.same(rent() + " " + current.unsaved, "4000 false", "rent saved before the letter opened")
        return true
    }

    function keepFailed() {
        window.saving = lost
        window.openFile(folder + "letter.docx")
        Find.same(window.waiting + current.fileName, "budget.xlsx", "waiting file and page after changes were lost")
        reachedEnd = true
        return true
    }

    Item {
        id: lost

        property bool saving
        readonly property bool failed: true
    }
}
