// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

EditedSheet {
    id: window

    property string rentBefore
    property Item slowDraft

    stages: [
        openSheet, changeOnce, leave, changeMind, leaveAgain, discard, backHome,
        openAnother, leaveAnother, checkPictures, openSheet, checkDiscarded, meetSlowDraft, waitForSlowDraft, seeItClosed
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
        leaveWithoutDraft(body)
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
        Find.same(body.document.unsaved, false, "unsaved after discarding")
        pageStack.navigateBack()
        return true
    }

    function meetSlowDraft() {
        if (!backHome())
            return false
        var slow = leftDocument.createObject(home)
        home.document = slow
        slow.drafting = true
        home.work()
        Find.same(pageStack.busy + " " + (home.document === slow), "false true", "asked or closed before the draft was written")
        Find.named(home, "panel").share()
        home.work()
        Find.same(home.sharing, undefined, "files shared before the draft was written")
        home.waiting = undefined
        slowDraft = slow
        return true
    }

    function waitForSlowDraft() {
        if (!Find.named(home, "busy").running)
            return false
        Find.same(home.document === slowDraft, true, "document still there while its draft takes long")
        slowDraft.drafted = true
        slowDraft.drafting = false
        return true
    }

    function seeItClosed() {
        if (!backHome())
            return false
        reachedEnd = true
        return true
    }

    Component {
        id: leftDocument

        Item {
            property string path: window.folder + window.fileName
            property string fileName: window.fileName
            property bool unsaved: true
            property bool drafting
            property bool drafted

            function takeOver() {
                return false
            }
        }
    }
}
