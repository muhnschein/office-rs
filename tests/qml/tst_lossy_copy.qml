// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0
import "find.js" as Find

LossyCopy {
    stages: [openSheet, begin, askForCopy, nameCopy, acceptLosses, seeCopy, backHome]

    function acceptLosses() {
        if (!askedAboutLosses())
            return false
        current.accept()
        return true
    }

    function seeCopy() {
        if (current.path !== copy || !sheet() || Recent.latest.path !== copy)
            return false
        Find.same(rent(sheet()) + " " + sheet().document.unsaved, "1000 false", "copy on show")
        Find.same(Recent.unsaved.length + " " + Recent.latest.unsaved, "0 false", "drafts left behind by a copy")
        pageStack.navigateBack()
        return true
    }
}
