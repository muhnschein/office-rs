// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "find.js" as Find

EditedSheet {
    id: window

    fileName: "budget.xlsx"
    stages: [
        openSheet, typeAndLeave, backHome, openSheet, checkTaken, typeMistake, answer, checkMistake,
        leaveFormula, backHome, openSheet, checkKept, answerDiscard, backHome, openSheet, checkDiscarded,
        addSheet, leaveNewSheet, backHome, checkList, openSheet, checkNewSheet, goAway
    ]
    property string rentBefore

    function type(body, name, text) {
        var field = Find.named(body, "field")
        body.type(name)
        field.put(text, text.length)
        Find.same(body.pending + " " + current.unsaved, "true true", "value still to be taken counts as unsaved")
    }

    function typeAndLeave() {
        var body = sheet()
        if (!body)
            return false
        rentBefore = rent(body)
        type(body, "B3", "1234")
        Find.same(body.document.unsaved, false, "file before the value is taken")
        pageStack.navigateBack()
        return true
    }

    function checkTaken() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body) + " " + body.document.unsaved, "1234 true", "value typed right before leaving")
        return true
    }

    function typeMistake() {
        type(sheet(), "B4", "=SUM(")
        pageStack.navigateBack()
        return true
    }

    function answer() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Leave without this formula?", "question about a formula with a mistake")
        pageStack.navigateBack()
        return true
    }

    function checkMistake() {
        var body = sheet()
        if (!body)
            return false
        var field = Find.named(body, "field")
        Find.same(field.text + " " + (field.problem.length > 0), "=SUM( true", "formula and its mistake after going back")
        pageStack.navigateBack()
        return true
    }

    function leaveFormula() {
        if (current.accept === undefined)
            return false
        current.accept()
        return true
    }

    function checkKept() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body) + " " + body.document.unsaved, "1234 true", "change from before the formula that was left")
        type(body, "B4", "=SUM(")
        leaveWithoutDraft(body)
        return true
    }

    function answerDiscard() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Save changes?", "question when the other changes are not kept either")
        Find.named(current, "other").clicked(null)
        return true
    }

    function checkDiscarded() {
        var body = sheet()
        if (!body)
            return false
        Find.same(rent(body) + " " + body.document.unsaved, rentBefore + " false", "value after discarding")
        return true
    }

    function addSheet() {
        sheet().changeSheets(0, "add", "")
        return true
    }

    function leaveNewSheet() {
        var body = sheet()
        if (!body)
            return false
        Find.same(body.page + " " + body.document.pageCount, "1 3", "new sheet in sight")
        pageStack.navigateBack()
        return true
    }

    function checkList() {
        Find.same(Recent.latest.place + Recent.latest.page, "1", "name of a sheet not yet saved in the list")
        return true
    }

    function checkNewSheet() {
        var body = sheet()
        if (!body)
            return false
        Find.same(body.page + " " + body.document.unsaved, "1 true", "new sheet in sight after opening again")
        return true
    }

    function goAway() {
        var body = sheet()
        var field = Find.named(body, "field")
        type(body, "A1", "=SUM(")
        current.goAway()
        Find.same(body.pending + field.problem, "true", "formula with a mistake while the app is in the background")
        field.put("=2", 2)
        current.goAway()
        Find.same(body.pending + " " + current.drafting, "false true", "value taken over when the app goes away")
        Find.same(body.typing + " " + field.text, "true =2", "cell still open when the app comes back")
        reachedEnd = true
        return true
    }
}
