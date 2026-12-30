// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import "find.js" as Find

HandedOverFile {
    fileName: "budget.xlsx"
    drafts: true
    stages: [openSheet, change, openLetter, letterOpens, openSheet, checkKept]

    function checkKept() {
        if (!body(fileName))
            return false
        Find.same(rent() + " " + current.unsaved, "4000 true", "rent in the draft kept when the letter opened")
        reachedEnd = true
        return true
    }
}
