// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0

Item {
    id: saving

    property Document document: Document { }
    property Page page
    property string fileName
    property bool leaving
    property var outcome
    property string told: "[]"

    function saveAndLeave() {
        leaving = true
        document.save()
    }

    function words(problem) {
        switch (problem) {
        case "read-only":
            //% "Not saved: this file or its folder can't be changed"
            return qsTrId("office-save-read-only")
        case "full":
            //% "Not saved: no space left"
            return qsTrId("office-save-full")
        case "unwritable":
            //% "Not saved: the file can't be written"
            return qsTrId("office-save-unwritable")
        default:
            //% "Not saved: something went wrong"
            return qsTrId("office-save-refused")
        }
    }

    function settle() {
        if (!page || page.status !== PageStatus.Active)
            return
        var ended = outcome
        outcome = undefined
        if (ended && ended.problem)
            tellProblem(ended.problem)
        else if (ended && JSON.stringify(ended.lost) !== told)
            tellLosses(ended.lost)
        else if (leaving && !document.unsaved)
            pageStack.pop()
    }

    function tellProblem(problem) {
        if (problem === "changed") {
            ask()
            return
        }
        leaving = false
        if (document.status === "ready")
            Notices.show(words(problem), Notice.Long)
    }

    function tellLosses(lost) {
        told = JSON.stringify(lost)
        if (lost.length > 0)
            pageStack.push(Qt.resolvedUrl("../pages/LossPage.qml"), { fileName: fileName, lost: lost })
        else
            settle()
    }

    function ask() {
        var question = pageStack.push(Qt.resolvedUrl("../pages/QuestionDialog.qml"), {
            //% "Replace the file?"
            title: qsTrId("office-replace-title"),
            //% "%1 was changed by something else since you opened it. Saving now replaces that with your version."
            text: qsTrId("office-replace-text").arg(fileName),
            //% "Replace"
            acceptText: qsTrId("office-replace-accept"),
            //% "Cancel"
            cancelText: qsTrId("office-replace-cancel")
        })
        question.accepted.connect(document.saveOver)
        question.rejected.connect(function() { saving.leaving = false })
    }

    Connections {
        target: saving.document
        onSaved: {
            saving.outcome = { problem: problem, lost: lost }
            later.restart()
        }
    }
    Connections {
        target: saving.page
        onStatusChanged: later.restart()
    }
    Timer {
        id: later

        interval: 0
        onTriggered: saving.settle()
    }
}
