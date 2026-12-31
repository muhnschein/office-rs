// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

EditedSheet {
    fileName: "letter.docx"
    stages: [openSheet, writeAndLeave, backHome, checkHeading, checkDiscarded]

    function writeAndLeave() {
        var body = sheet()
        if (!body)
            return false
        if (!body.document.unsaved) {
            body.document.paste("New ")
            return false
        }
        Find.same(Recent.latest.place, "", "heading in the list before leaving")
        body.moveTo(0, 0, 400)
        pageStack.navigateBack()
        return true
    }

    function checkHeading() {
        if (!Recent.latest.unsaved || !Recent.latest.picture)
            return false
        Find.same(Recent.latest.place, "What to sow", "heading in the list with the draft")
        Recent.discard([Recent.latest.path])
        return true
    }

    function checkDiscarded() {
        if (Recent.latest.unsaved)
            return false
        Find.same(Recent.latest.place, "", "heading in the list after discarding")
        reachedEnd = true
        return true
    }
}
