// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import "find.js" as Find

EditedSheet {
    id: window

    function place() {
        return current.canAccept === undefined ? null : Find.named(current, "place")
    }

    function rename(name) {
        Find.named(current, "name").text = name
    }

    function begin() {
        if (!sheet())
            return false
        change("1000")
        return true
    }

    onStageChanged: reachedEnd = stage === stages.length
}
