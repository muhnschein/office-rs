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
    property bool sharing
    property bool copying
    readonly property bool away: leaving || sharing || copying
    readonly property bool busy: document.saving || outcome !== undefined
    property var outcome

    signal saved()
    signal copyWanted()
    signal copied(string path)
    signal finished()

    function saveAndLeave() {
        leaving = true
        document.save()
    }

    function saveAndShare() {
        sharing = true
        document.save()
    }

    function saveCopy(path) {
        if (document.saving)
            return
        copying = true
        document.saveCopy(path)
    }

    function stop() {
        leaving = false
        sharing = false
        copying = false
    }

    function words(problem) {
        switch (problem) {
        case "taken":
            //% "Not saved: a file with this name already exists"
            return qsTrId("office-save-taken")
        case "name":
            //% "Not saved: this name can't be used in that folder"
            return qsTrId("office-save-name")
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
            tellProblem(ended)
        else if (ended && ended.copy)
            copied(ended.copy)
        else if (leaving && !document.unsaved)
            pageStack.pop()
        else if (sharing && !document.saving) {
            sharing = false
            saved()
        } else if (leaving && !document.saving)
            leaving = false
        else if (ended && !document.unsaved)
            finished()
    }

    function tellProblem(ended) {
        if (ended.problem === "changed") {
            replace()
        } else if (ended.problem === "lossy") {
            lose(ended)
        } else {
            stop()
            if (document.status === "ready")
                Notices.show(words(ended.problem), Notice.Long)
        }
    }

    function replacing() {
        return {
            //% "Replace the file?"
            title: qsTrId("office-replace-title"),
            //% "%1 was changed by something else since you opened it. Saving now replaces that with your version."
            text: qsTrId("office-replace-text").arg(fileName),
            //% "Replace"
            acceptText: qsTrId("office-replace-accept"),
            //% "Cancel"
            cancelText: qsTrId("office-replace-cancel"),
            otherText: qsTrId("office-copy-accept")
        }
    }

    function replace() {
        var question = ask("../pages/QuestionDialog.qml", replacing())
        question.accepted.connect(document.saveOver)
        question.otherChosen.connect(function() {
            stop()
            pageStack.pop(page, PageStackAction.Immediate)
            copyWanted()
        })
    }

    function lose(ended) {
        var question = ask("../pages/LossDialog.qml", {
            fileName: ended.copy ? ended.copy.split("/").pop() : fileName,
            lost: ended.lost
        })
        question.accepted.connect(function() {
            if (ended.copy)
                document.saveCopyOver(ended.copy)
            else
                document.saveOver()
        })
    }

    function ask(dialog, properties) {
        properties.saving = true
        var question = pageStack.push(Qt.resolvedUrl(dialog), properties)
        question.rejected.connect(stop)
        return question
    }

    //% "Saved"
    onFinished: Notices.show(qsTrId("office-document-saved"), Notice.Short)

    Connections {
        target: saving.document
        onSaved: {
            saving.outcome = { problem: problem, lost: lost }
            later.restart()
        }
        onCopied: {
            saving.outcome = { problem: problem, lost: lost, copy: path }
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
