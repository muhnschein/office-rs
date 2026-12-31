// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

EditedSheet {
    property string rentBefore

    stages: [
        openSheet, changeOnce, leave, changeMind, leaveAgain, discard, backHome,
        openAnother, leaveAnother, checkPictures, openSheet, checkDiscarded
    ]

    function changeOnce() {
        var body = sheet()
        if (!body)
            return false
        rentBefore = rent(body)
        Find.same(rentBefore !== "" && rentBefore !== "4000", true, "a rent of its own before the change")
        countFinished()
        change("4000")
        return true
    }

    function leave() {
        var body = sheet()
        if (!body || !body.document.unsaved)
            return false
        pageStack.navigateBack()
        return true
    }

    function changeMind() {
        if (current.accept === undefined)
            return false
        pageStack.navigateBack()
        return true
    }

    function leaveAgain() {
        var body = sheet()
        if (!body)
            return false
        Find.same(current, home.document, "page after going back from the question")
        Find.same(body.document.unsaved, true, "unsaved after going back from the question")
        settle()
        Find.same(finished, 0, "times a save was told with letters typed since")
        Find.same(rent(body), "4000", "rent after going back from the question")
        pageStack.navigateBack()
        return true
    }

    function discard() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Save changes?", "question on leaving again")
        Find.named(current, "other").clicked(null)
        return true
    }

    function openAnother() {
        home.choose(folder + "budget.xlsx", "budget.xlsx")
        return true
    }

    function leaveAnother() {
        if (current === home || !sheet())
            return false
        pageStack.navigateBack()
        return true
    }

    function checkPictures() {
        if (!picturesOf("budget.xlsx"))
            return false
        Find.same(picturesOf("signed.xlsx"), "", "picture of a file with changes that were discarded")
        return true
    }

    function checkDiscarded() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body), rentBefore, "rent after discarding the change")
        reachedEnd = true
        return true
    }
}
