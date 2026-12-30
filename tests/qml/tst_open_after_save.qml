// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import "find.js" as Find

HandedOverFile {
    fileName: "signed.xlsx"
    stages: [openSheet, change, openLetter, save, acceptLosses, letterOpens, openSheet, checkSaved]

    function save() {
        if (!isAsked())
            return false
        current.accept()
        return true
    }

    function acceptLosses() {
        if (current.lost === undefined)
            return false
        current.accept()
        return true
    }

    function checkSaved() {
        if (!body(fileName))
            return false
        Find.same(rent() + " " + current.unsaved, "4000 false", "rent saved before the letter opened")
        reachedEnd = true
        return true
    }
}
