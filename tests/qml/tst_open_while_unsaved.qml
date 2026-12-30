// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import "find.js" as Find

HandedOverFile {
    fileName: "budget.xlsx"
    stages: [openSheet, change, openLetter, cancel, openLetter, discard, letterOpens, openSheet, checkDiscarded]

    function discard() {
        if (!isAsked())
            return false
        Find.named(current, "other").clicked(null)
        return true
    }

    function checkDiscarded() {
        if (!body(fileName))
            return false
        Find.same(rent() + " " + current.unsaved, "820 false", "rent after the change was discarded")
        reachedEnd = true
        return true
    }
}
