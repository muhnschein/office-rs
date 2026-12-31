// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0
import "find.js" as Find

PassedOnFile {
    readonly property string copy: folder + "signed (copy).xlsx"

    function askForCopy() {
        if (!sheet() || !current.shown || !sheet().document.unsaved)
            return false
        Find.named(sheet(), "saveCopy").clicked()
        return true
    }

    function nameCopy() {
        if (!place())
            return false
        Find.same(place().path(), copy, "suggested copy")
        Find.same(Find.named(current, "words").visible, true, "words about unsaved changes")
        Find.same(Find.named(current, "words").text, "Your changes go into the copy, not into signed.xlsx.", "words about unsaved changes")
        place().done()
        return true
    }

    function askedAboutLosses() {
        if (current.lost === undefined)
            return false
        Find.same(current.fileName + " " + current.lost.length, "signed (copy).xlsx 1", "losses asked about before a copy")
        Find.same(Files.problem(folder, "signed (copy)", "xlsx"), "", "copy written before its losses were accepted")
        return true
    }
}
