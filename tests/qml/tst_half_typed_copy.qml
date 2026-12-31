// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

PassedOnFile {
    id: window

    fileName: "budget.xlsx"
    stages: [
        openSheet, meetMistake, shareTyped, seeQuestion, cancelTyped, seeCancelled, copyTyped, nameCopy, seeCopy, backHome, openSheet, seeOriginal
    ]
    property string rentBefore
    property int shared

    function type(text) {
        var body = sheet()
        var field = Find.named(body, "field")
        if (!body.typing)
            body.type("B3")
        field.put(text, text.length)
        return field
    }

    function choose(name) {
        Find.named(sheet(), name).clicked()
    }

    function meetMistake() {
        if (!sheet())
            return false
        rentBefore = rent(sheet())
        current.sharer = shares
        var field = type("=SUM(")
        choose("share")
        Find.same(sheet().document.checking + " " + (field.problem.length > 0), "false true", "file shared, and mistake shown")
        field.problem = ""
        choose("saveCopy")
        Find.same(pageStack.busy + " " + (field.problem.length > 0), "false true", "place for a copy asked, and mistake shown")
        return true
    }

    function shareTyped() {
        type("1234")
        choose("share")
        return true
    }

    function seeQuestion() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Save before sharing?", "question about a value typed right before sharing")
        Find.same(shared, 0, "files shared before the answer")
        current.reject()
        return true
    }

    function cancelTyped() {
        if (!sheet())
            return false
        Find.named(sheet(), "field").cancelled()
        return true
    }

    function seeCancelled() {
        if (!sheet())
            return false
        Find.same(rent(sheet()) + " " + sheet().document.unsaved, rentBefore + " false", "value after not sharing and the cross")
        return true
    }

    function copyTyped() {
        type("4321")
        choose("saveCopy")
        return true
    }

    function nameCopy() {
        if (!place())
            return false
        Find.same(Find.named(current, "words").visible, true, "words about unsaved changes")
        rename("Third")
        current.accept()
        return true
    }

    function seeCopy() {
        if (current.fileName !== "Third.xlsx" || !sheet())
            return false
        Find.same(rent(sheet()) + " " + sheet().document.unsaved, "4321 false", "value typed right before the copy")
        pageStack.navigateBack()
        return true
    }

    function seeOriginal() {
        if (!sheet())
            return false
        Find.same(rent(sheet()) + " " + sheet().document.unsaved, rentBefore + " false", "original after the copy")
        return true
    }

    QtObject {
        id: shares

        function share() {
            ++window.shared
        }
    }
}
