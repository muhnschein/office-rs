// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

Item {
    id: saving

    property Document document: Document { }
    property Page page
    property string fileName
    property bool leaving
    property var outcome
    property string told: "[]"

    signal finished()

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
        case "memory":
            //% "Not saved: this document is too large to be saved on this phone"
            return qsTrId("office-save-memory")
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
        else if (ended && ended.lost.length > 0 && JSON.stringify(ended.lost) !== told)
            tellLosses(ended.lost)
        else if (leaving && !document.unsaved)
            pageStack.pop()
        else if (ended && !document.unsaved)
            finished()
    }

    function tellProblem(problem) {
        if (problem === "changed" || problem === "lossy") {
            ask(problem === "changed" ? replacing() : losing())
            return
        }
        leaving = false
        if (document.status === "ready")
            Notices.show(words(problem), Notice.Long)
    }

    function tellLosses(lost) {
        told = JSON.stringify(lost)
        pageStack.push(Qt.resolvedUrl("../pages/LossPage.qml"), { fileName: fileName, lost: lost })
    }

    function replacing() {
        return {
            //% "Replace the file?"
            title: qsTrId("office-replace-title"),
            //% "%1 was changed by something else since you opened it. Saving now replaces that with your version."
            text: qsTrId("office-replace-text").arg(fileName),
            //% "Replace"
            acceptText: qsTrId("office-replace-accept")
        }
    }

    function losing() {
        return {
            //% "Lose parts of the document?"
            title: qsTrId("office-lossy-title"),
            //% "Kirjo can't keep everything in %1 this time. Parts it doesn't know, such as some formatting, pictures or notes, would be gone from the file."
            text: qsTrId("office-lossy-text").arg(fileName),
            //% "Save anyway"
            acceptText: qsTrId("office-lossy-accept")
        }
    }

    function ask(words) {
        //% "Cancel"
        words.cancelText = qsTrId("office-replace-cancel")
        var question = pageStack.push(Qt.resolvedUrl("../pages/QuestionDialog.qml"), words)
        question.accepted.connect(document.saveOver)
        question.rejected.connect(function() { saving.leaving = false })
    }

    //% "Saved"
    onFinished: Notices.show(qsTrId("office-document-saved"), Notice.Short)

    Connections {
        target: saving.document
        onSaved: {
            saving.outcome = { problem: problem, lost: lost }
            later.restart()
        }
        onUndrawn: {
            //% "Too little memory to show everything. Save your changes, then close Kirjo."
            Notices.show(qsTrId("office-document-undrawn"), Notice.Long)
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
