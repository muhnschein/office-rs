// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import "find.js" as Find

LossyCopy {
    stages: [openSheet, begin, askForCopy, nameCopy, refuseLosses, seeSheet]

    function refuseLosses() {
        if (!askedAboutLosses())
            return false
        current.reject()
        return true
    }

    function seeSheet() {
        if (!sheet() || !current.shown)
            return false
        Find.same(current.path + " " + sheet().document.unsaved, folder + "signed.xlsx true", "sheet on show after its copy was called off")
        return true
    }
}
