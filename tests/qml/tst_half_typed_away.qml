// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

EditedSheet {
    id: window

    fileName: "budget.xlsx"
    stages: [
        openSheet, addSheet, fillNewSheet, goAway, goAwayAgain, goAwayOnceMore, cancel, checkCancelled,
        backHome, openSheet, checkReopened, leaveCancelled, backHome, openSheet, checkReopened,
        leaveLent, leaveFormula, backHome, openSheet, checkReopened, enterLent, checkEntered
    ]
    readonly property string before: " 7"

    function addSheet() {
        var body = sheet()
        if (!body)
            return false
        body.changeSheets(0, "add", "")
        return true
    }

    function fillNewSheet() {
        var body = sheet()
        if (!body || body.page !== 1)
            return false
        body.document.changeCell(1, "A2", "7")
        return true
    }

    function goAway() {
        var body = sheet()
        if (!body)
            return false
        var field = Find.named(body, "field")
        typeInto(body, "A1", "=SUM(")
        current.goAway()
        Find.same(body.pending + field.problem, "true", "formula with a mistake while the app is in the background")
        field.put("=2", 2)
        current.goAway()
        Find.same(body.pending + " " + current.drafting, "false true", "value taken over when the app goes away")
        Find.same(body.typing + " " + field.text, "true =2", "cell still open when the app comes back")
        return true
    }

    function lend(text) {
        var body = sheet()
        if (!body || current.drafting)
            return null
        var field = Find.named(body, "field")
        if (!body.typing)
            body.type("A1")
        field.put(text, text.length)
        current.goAway()
        return field
    }

    function inputs(body) {
        return body.inputOf("A1") + " " + body.inputOf("A2")
    }

    function goAwayAgain() {
        return !!lend("1.50")
    }

    function goAwayOnceMore() {
        var field = lend("1.5")
        if (!field)
            return false
        field.put("1.55", 4)
        return true
    }

    function cancel() {
        var body = sheet()
        if (!body)
            return false
        Find.named(body, "field").cancelled()
        Find.same(body.typing + " " + body.blocked, "false true", "cell closed and taps held back while the value is taken back")
        return true
    }

    function checkCancelled() {
        var body = sheet()
        if (!body)
            return false
        Find.same(inputs(body) + " " + body.blocked, before + " false", "cells after the cross")
        pageStack.navigateBack()
        return true
    }

    function checkReopened() {
        var body = sheet()
        if (!body)
            return false
        Find.same(inputs(body), before, "cells after opening again")
        return true
    }

    function leaveCancelled() {
        var field = lend("=5")
        if (!field)
            return false
        field.cancelled()
        pageStack.navigateBack()
        return true
    }

    function leaveLent() {
        var field = lend("=5")
        if (!field)
            return false
        field.put("=5+", 3)
        pageStack.navigateBack()
        return true
    }

    function enterLent() {
        var field = lend("=6")
        if (!field)
            return false
        current.view.accept()
        return true
    }

    function checkEntered() {
        var body = sheet()
        if (!body)
            return false
        body.cancel()
        Find.same(body.document.working + " " + body.inputOf("A1"), "false =6", "cell after enter and the cross in the next one")
        lend("=8")
        Find.same(body.pending, false, "value taken over still to be taken")
        body.document.answered(body.lent, "refused")
        Find.same(body.pending, true, "refused value still to be taken")
        body.cancel()
        Find.same(body.blocked, false, "something taken back of a value that was refused")
        reachedEnd = true
        return true
    }
}
