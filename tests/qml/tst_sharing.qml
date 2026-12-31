// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

PassedOnFile {
    readonly property string path: folder + fileName

    fileName: "budget.xlsx"
    stages: [
        openSheet, begin, shareUnsaved, cancelSharing, shareUnsaved, shareWithoutChanges,
        shareUnsaved, saveAndShare, seeShared, failBeforeSharing,
        replaceBehind, shareReplaced, seeNothingShared, backHome
    ]

    function takeShared() {
        var taken = shares.taken
        shares.taken = ""
        return taken
    }

    function shareUnsaved() {
        if (!sheet() || !sheet().document.unsaved)
            return false
        current.sharer = shares
        Find.named(sheet(), "share").clicked()
        return true
    }

    function asked() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Save before sharing?", "question before sharing")
        return true
    }

    function cancelSharing() {
        if (!asked())
            return false
        current.reject()
        return true
    }

    function shareWithoutChanges() {
        if (current.path === undefined) {
            if (asked())
                Find.named(current, "other").clicked(null)
            return false
        }
        if (current.path !== path || shares.taken === "")
            return false
        Find.same(takeShared(), path, "shared without the changes")
        Find.same(sheet().document.unsaved, true, "unsaved after sharing without the changes")
        return true
    }

    function saveAndShare() {
        if (!asked())
            return false
        current.accept()
        return true
    }

    function seeShared() {
        if (current.path === undefined || shares.taken === "")
            return false
        Find.same(takeShared(), path, "shared after saving")
        Find.same(sheet().document.unsaved + " " + current.shown, "false true", "unsaved, and sheet in sight, after saving and sharing")
        return true
    }

    function failBeforeSharing() {
        var saving = Find.named(current, "saving")
        saving.sharing = true
        Find.same(current.shown, false, "sheet in sight while it is saved to be shared")
        saving.outcome = { problem: "full", lost: [] }
        saving.settle()
        saving.settle()
        Find.same(current.shown + " " + sheet().document.checking, "true false", "sheet in sight, and sharing after a failed save")
        return true
    }

    function replaceBehind() {
        if (!sheet())
            return false
        other.path = current.path
        return true
    }

    function shareReplaced() {
        if (!other.done)
            return false
        current.sharer = shares
        Find.named(sheet(), "share").clicked()
        Find.same(sheet().document.checking, true, "file checked before it is shared")
        return true
    }

    function seeNothingShared() {
        if (sheet().document.checking)
            return false
        Find.same(takeShared(), "", "shared a file that something else changed")
        Find.same(Notices._currentNotice.text.indexOf("Not shared"), 0, "notice about a changed file")
        pageStack.navigateBack()
        return true
    }

    QtObject {
        id: shares

        property string taken

        function share(paths) {
            taken += paths.join()
        }
    }

    Document {
        id: other

        property bool done

        layoutWidth: 400
        onStatusChanged: if (status === "ready" && !unsaved && !done) {
            changeCell(0, "B3", "3000")
            save()
        }
        onSaved: done = true
    }
}
