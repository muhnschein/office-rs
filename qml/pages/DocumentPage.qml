// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../document"
import "../files"

Page {
    id: documentPage

    property alias path: file.path
    property string fileName
    property bool fresh
    property var sharer: sharing
    readonly property bool unsaved: file.unsaved
    readonly property bool drafting: file.drafting
    readonly property bool drafted: file.drafted
    readonly property bool shown: ready && !saving.away
    readonly property bool ready: file.status === "ready"
    readonly property bool failed: file.status === "failed"
    readonly property real leastTextWidth: 144
    property real textZoom: Theme.fontSizeSmall / 11

    signal copied(string path)

    function problem(name) {
        switch (name) {
        case "unknown":
            //% "This is not a document Kirjo knows"
            return qsTrId("office-document-unknown")
        case "missing":
            //% "This file is gone"
            return qsTrId("office-document-missing")
        case "card-out":
            //% "This file is on a memory card that isn't inserted"
            return qsTrId("office-document-card-out")
        case "unreadable":
            //% "This file can't be read"
            return qsTrId("office-document-unreadable")
        case "too-large":
            //% "This file is too large for this phone"
            return qsTrId("office-document-too-large")
        case "locked":
            //% "Documents with a password can't be opened yet"
            return qsTrId("office-document-locked")
        case "memory":
            //% "This document needs more memory than this phone has"
            return qsTrId("office-document-memory")
        case "lost":
            //% "The changes since you last saved are lost"
            return qsTrId("office-document-lost")
        case "kept":
            //% "Kirjo had to close this document"
            return qsTrId("office-document-kept")
        case "draft":
            //% "Your unsaved changes to this file can't be opened"
            return qsTrId("office-document-draft")
        default:
            //% "This document can't be opened"
            return qsTrId("office-document-damaged")
        }
    }

    function hint(name) {
        switch (name) {
        case "missing":
            //% "It was moved, renamed or deleted"
            return qsTrId("office-document-missing-hint")
        case "memory":
            //% "Close Kirjo before you open another document"
            return qsTrId("office-document-memory-hint")
        case "lost":
            //% "The file is as you last saved it. If it can't be opened again, close Kirjo first."
            return qsTrId("office-document-lost-hint")
        case "kept":
            //% "Your unsaved changes are kept as they were a moment ago. Close Kirjo, then open the file again."
            return qsTrId("office-document-kept-hint")
        case "draft":
            //% "To open the file as you last saved it, hold it in the list and discard the changes."
            return qsTrId("office-document-draft-hint")
        case "damaged":
            //% "The file is damaged, or made in a way Kirjo doesn't know"
            return qsTrId("office-document-damaged-hint")
        default:
            return ""
        }
    }

    function saveAndLeave() {
        saving.saveAndLeave()
    }

    function begin() {
        if (!fresh || status !== PageStatus.Active || !body.item)
            return
        fresh = false
        if (file.kind === "text")
            body.item.write({ x: 0, y: 0 })
    }

    function share() {
        if (!file.unsaved) {
            shareSaved()
            return
        }
        var question = pageStack.push(Qt.resolvedUrl("QuestionDialog.qml"), {
            //% "Save before sharing?"
            title: qsTrId("office-share-save-title"),
            //% "%1 has changes that are not saved yet. Only what is saved can be shared."
            text: qsTrId("office-share-save-text").arg(fileName),
            acceptText: qsTrId("office-leave-save"),
            cancelText: qsTrId("office-replace-cancel"),
            //% "Share without the changes"
            otherText: qsTrId("office-share-save-other")
        })
        question.accepted.connect(saving.saveAndShare)
        question.otherChosen.connect(function() {
            pageStack.pop(documentPage)
            shareSaved()
        })
    }

    function shareSaved() {
        file.checkFile()
    }

    function shareChecked(asRead) {
        if (asRead)
            sharer.share([path])
        else
            //% "Not shared: something else changed, moved or deleted this file. Save a copy and share that."
            Notices.show(qsTrId("office-share-gone"), Notice.Long)
    }

    function saveCopy() {
        var dialog = pageStack.push(Qt.resolvedUrl("CopyDialog.qml"), { path: path, unsaved: file.unsaved })
        dialog.chosen.connect(saving.saveCopy)
    }

    function openCopy(path) {
        if (body.item) {
            var at = body.item.position()
            file.rememberIn(path, at.page, at.x, at.y)
        }
        copied(path)
    }

    function remember() {
        if (!body.item)
            return
        var at = body.item.position()
        file.remember(at.page, at.x, at.y)
    }

    function leave() {
        file.keepDraft()
        remember()
        if (!body.item)
            return
        var at = body.item.position()
        file.picture(at.page, at.x, at.y, body.width / body.item.zoom)
    }

    function recall() {
        var at = file.recall()
        if (at.page !== undefined)
            body.item.moveTo(at.page, at.x, at.y)
        remember()
    }

    allowedOrientations: Orientation.All
    backNavigation: !(body.item && body.item.dragging) && !file.saving

    onStatusChanged: {
        if (status === PageStatus.Deactivating)
            leave()
        begin()
    }
    onFailedChanged: {
        if (failed && (status === PageStatus.Deactivating || status === PageStatus.Inactive))
            Notices.show(problem(file.problem), Notice.Long)
    }

    Connections {
        target: Qt.application
        onActiveChanged: {
            if (!Qt.application.active)
                documentPage.leave()
        }
        onAboutToQuit: file.keepDraft()
    }

    Document {
        id: file

        layoutWidth: Math.max(documentPage.leastTextWidth, documentPage.width / documentPage.textZoom)
        onChecked: documentPage.shareChecked(asRead)
        onOutdated: {
            //% "This file was changed by something else. You see your version, which is not saved yet."
            Notices.show(qsTrId("office-document-outdated"), Notice.Long)
        }
        onUndrafted: {
            //% "Kirjo can't keep your changes for now. Save them before you close it."
            Notices.show(qsTrId("office-document-undrafted"), Notice.Long)
        }
    }
    Saving {
        id: saving

        objectName: "saving"
        document: file
        page: documentPage
        fileName: documentPage.fileName
        onSaved: documentPage.shareSaved()
        onCopyWanted: documentPage.saveCopy()
        onCopied: documentPage.openCopy(path)
    }
    ShareFiles {
        id: sharing

        objectName: "sharing"
    }

    SilicaFlickable {
        anchors.fill: parent
        visible: !documentPage.shown

        PageHeader {
            title: documentPage.fileName
        }
        BusyLabel {
            objectName: "opening"
            running: file.status === "opening"
            //% "Opening document"
            text: qsTrId("office-document-opening")
        }
        BusyLabel {
            objectName: "leaving"
            running: saving.away && file.saving
            //% "Saving document"
            text: qsTrId("office-document-saving")
        }
        ViewPlaceholder {
            objectName: "problem"
            enabled: documentPage.failed
            text: documentPage.failed ? documentPage.problem(file.problem) : ""
            hintText: documentPage.failed ? documentPage.hint(file.problem) : ""
        }
    }

    Component {
        id: textBody

        TextBody {
            document: file
            title: documentPage.fileName
            leastPageWidth: documentPage.leastTextWidth
            onZoomed: documentPage.textZoom = to
        }
    }
    Component {
        id: sheetBody

        SheetBody {
            document: file
            title: documentPage.fileName
        }
    }
    Component {
        id: slidesBody

        SlidesBody {
            document: file
            title: documentPage.fileName
        }
    }

    Loader {
        id: body

        objectName: "body"
        anchors.fill: parent
        active: documentPage.ready
        visible: documentPage.shown
        sourceComponent: ({ text: textBody, sheet: sheetBody, slides: slidesBody })[file.kind]
        onLoaded: {
            documentPage.recall()
            documentPage.begin()
        }
    }
}
