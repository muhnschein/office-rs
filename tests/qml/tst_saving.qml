// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../../qml/pages"
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int stage
    property int finished
    readonly property string signed: Qt.resolvedUrl("../documents/signed.xlsx").toString().replace("file://", "")
    readonly property Item current: pageStack.currentPage
    readonly property bool settled: !!current && !pageStack.busy && current.status === PageStatus.Active
    property Item home
    readonly property var stages: [
        openSigned, changeAndLeave, backHome, checkListed,
        openSigned, checkDraftAndLeave, saveOnLeaving, readLosses, backHome,
        openSigned, checkSavedAndChange, saveByMenu, failAndMeetAnotherVersion, keepAnotherVersion,
        meetLosses, saveAnyway, changeAgain, leave, changeMind, leaveAgain, discard, backHome,
        openSigned, checkDiscarded, meetSlowDraft, seeItClosed
    ]

    function sheet() {
        var body = current.ready ? Find.named(current, "body").item : null
        return body && body.document && !body.document.working ? body : null
    }

    function settle(told, lost) {
        var saving = Find.named(current, "saving")
        saving.told = told
        saving.outcome = { problem: "", lost: lost }
        saving.settle()
    }

    function rent(body) {
        return body.document.place(0, 0, 0, 150, 45).input
    }

    function openSigned() {
        home = home || current
        if (current !== home)
            return false
        Find.same(home.document, null, "document left behind on the first page")
        home.openOnceActive(signed, "signed.xlsx")
        return true
    }

    function leaveWithoutDraft(body) {
        var file = body.document
        file.savingChanged.connect(function() {
            if (!file.drafting && file.drafted)
                file.drafted = false
        })
        pageStack.navigateBack()
    }

    function checkListed() {
        if (!Recent.latest.unsaved)
            return false
        Find.same(Recent.latest.path, signed, "unsaved file on top of the list")
        return true
    }

    function checkDraftAndLeave() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body), "1000", "rent in the draft")
        Find.same(body.document.unsaved, true, "a draft counts as unsaved")
        change("1001")
        leaveWithoutDraft(body)
        return true
    }

    function change(input) {
        var body = sheet()
        body.document.changeCell(0, "B3", input)
    }

    function changeAndLeave() {
        var body = sheet()
        if (!body)
            return false
        if (!body.document.unsaved) {
            Find.same(rent(body), "820", "rent before the change")
            Find.same(Find.named(body, "save").enabled, false, "Save in the menu without a change")
            Find.same(Find.named(body, "grid").boundsBehavior, Flickable.DragOverBounds, "menu can be pulled out of a sheet")
            change("1000")
            return false
        }
        Find.same(rent(body), "1000", "rent after the change")
        Find.same(Find.named(body, "save").enabled, true, "Save in the menu after a change")
        pageStack.navigateBack()
        return true
    }

    function saveOnLeaving() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Save changes?", "question on leaving")
        Find.same(current.text, "signed.xlsx has changes that are not saved yet.", "words of the question")
        Find.same([current.cancelText, current.acceptText, current.otherText].join(", "), "Cancel, Save, Discard changes", "answers to the question")
        current.accept()
        return true
    }

    function readLosses() {
        if (current.lost === undefined)
            return false
        Find.same(current.words(current.lost[0].kind, current.lost[0].count), "1 digital signature", "loss told")
        Find.same(current.lost.length, 1, "losses told")
        Find.same(Find.named(current, "losses").count, 1, "losses listed")
        pageStack.navigateBack()
        return true
    }

    function backHome() {
        return current === home && !home.document
    }

    function checkSavedAndChange() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body), "1001", "rent after saving on leaving")
        Find.same(Recent.latest.unsaved, false, "a saved file is listed as unsaved")
        Find.named(current, "saving").finished.connect(function() { ++window.finished })
        settle("something lost before", [])
        Find.same(finished, 1, "times a clean save was told after one with losses")
        change("2000")
        return true
    }

    function saveByMenu() {
        var body = sheet()
        if (!body || !body.document.unsaved)
            return false
        Find.named(body, "save").clicked()
        Find.same(current.backNavigation, false, "way back during a save")
        return true
    }

    function failAndMeetAnotherVersion() {
        var body = sheet()
        if (!body || body.document.saving)
            return false
        var saving = Find.named(current, "saving")
        if (body.document.unsaved || saving.outcome)
            return false
        Find.same(current.backNavigation, true, "way back after a save")
        Find.same(finished, 2, "times a save was told")
        Find.same(Notices._currentNotice.text, "Saved", "words after a save")
        change("3000")
        saving.leaving = true
        Find.same(current.shown, false, "sheet in sight while leaving")
        saving.outcome = { problem: "full", lost: [] }
        saving.settle()
        Find.same(current.shown, true, "sheet back in sight after a failed save")
        saving.outcome = { problem: "changed", lost: [] }
        saving.settle()
        return true
    }

    function keepAnotherVersion() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Replace the file?", "question about a changed file")
        current.reject()
        return true
    }

    function leave() {
        if (!sheet())
            return false
        leaveWithoutDraft(sheet())
        return true
    }

    function changeMind() {
        if (current.accept === undefined)
            return false
        pageStack.navigateBack()
        return true
    }

    function meetLosses() {
        if (!sheet())
            return false
        var saving = Find.named(current, "saving")
        Find.same(saving.words("memory"), "Not saved: this document is too large to be saved on this phone", "words about a document too large to be saved")
        saving.outcome = { problem: "lossy", lost: [] }
        saving.settle()
        return true
    }

    function saveAnyway() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Lose parts of the document?", "question about losses")
        Find.same(current.text.indexOf("signed.xlsx") > 0, true, "file named in the question about losses")
        Find.same(current.acceptText + ", " + current.cancelText, "Save anyway, Cancel", "answers to the question about losses")
        current.accept()
        return true
    }

    function changeAgain() {
        var body = sheet()
        if (!body || body.document.saving)
            return false
        Find.same(body.document.unsaved, false, "unsaved after saving anyway")
        change("4000")
        return true
    }

    function leaveAgain() {
        var body = sheet()
        if (!body)
            return false
        Find.same(current, home.document, "page after going back from the question")
        Find.same(body.document.unsaved, true, "unsaved after going back from the question")
        var before = finished
        settle("[]", [])
        Find.same(finished, before, "times a save was told with letters typed since")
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

    function checkDiscarded() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body), "3000", "rent after discarding the last change")
        Find.same(body.document.unsaved, false, "unsaved after discarding")
        pageStack.navigateBack()
        return true
    }

    function meetSlowDraft() {
        if (!backHome())
            return false
        var slow = leftDocument.createObject(home)
        home.document = slow
        home.work()
        Find.same(pageStack.busy + " " + (home.document === slow), "false true", "asked or closed before the draft was written")
        slow.drafted = true
        slow.drafting = false
        return true
    }

    function seeItClosed() {
        if (!backHome())
            return false
        reachedEnd = true
        return true
    }

    initialPage: Component { HomePage { } }

    Component {
        id: leftDocument

        Item {
            property string path: window.signed
            property string fileName: "signed.xlsx"
            property bool unsaved: true
            property bool drafting: true
            property bool drafted
        }
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (window.settled && window.stages[window.stage]())
                ++window.stage
        }
    }
}
