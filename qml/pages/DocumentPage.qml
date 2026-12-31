// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../document"
import "../files"

Page {
    id: documentPage

    property alias path: file.path
    property alias document: file
    readonly property alias view: body.item
    property string fileName
    readonly property bool halfTyped: !!(body.item && body.item.pending)
    readonly property bool unsaved: file.unsaved || halfTyped
    property bool fresh
    property var sharer: sharing
    readonly property bool drafting: file.drafting
    readonly property bool drafted: file.drafted && !halfTyped
    readonly property bool onlyHalfTyped: halfTyped && (file.drafted || !file.unsaved)
    readonly property bool leaving: saver.leaving
    readonly property bool saving: saver.busy
    readonly property bool shown: ready && !saver.away
    readonly property bool ready: file.status === "ready"
    readonly property bool failed: file.status === "failed"
    readonly property bool hidden: file.problem === "unreadable" || file.problem === "missing"
    readonly property string trouble: hidden && !App.reaches(path) ? "out-of-reach" : file.problem
    readonly property real leastTextWidth: 144
    property bool undrafted
    readonly property bool warningDue: undrafted && unsaved && shown && !saving
    property real textZoom: Theme.fontSizeSmall / 11
    property Page contents

    signal copied(string path)

    function replaced() {
        return file.replaced()
    }

    function problem(name) {
        switch (name) {
        case "unknown":
            //% "This is not a document Alcedo knows"
            return qsTrId("office-document-unknown")
        case "not-yet":
            //% "Presentations from LibreOffice can't be opened yet"
            return qsTrId("office-document-not-yet")
        case "empty":
            //% "This file is empty"
            return qsTrId("office-document-empty")
        case "too-old":
            //% "This file is from an Office version older than 1997"
            return qsTrId("office-document-too-old")
        case "missing":
            //% "This file is gone"
            return qsTrId("office-document-missing")
        case "card-out":
            //% "This file is on a memory card that isn't inserted"
            return qsTrId("office-document-card-out")
        case "unreadable":
            //% "This file can't be read"
            return qsTrId("office-document-unreadable")
        case "out-of-reach":
            //% "Alcedo isn't allowed to open files in this folder"
            return qsTrId("office-document-out-of-reach")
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
            //% "Alcedo had to close this document"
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
        case "unknown":
            //% "Alcedo opens texts, sheets and slides, such as docx, xlsx and pptx files"
            return qsTrId("office-document-unknown-hint")
        case "not-yet":
            //% "Save it as pptx in LibreOffice to open it here"
            return qsTrId("office-document-not-yet-hint")
        case "unreadable":
            //% "You may not have permission to read it"
            return qsTrId("office-document-unreadable-hint")
        case "empty":
            //% "If you downloaded it, try the download again"
            return qsTrId("office-document-empty-hint")
        case "too-large":
            //% "Open it on a computer"
            return qsTrId("office-document-too-large-hint")
        case "locked":
            //% "Save it without a password to open it here"
            return qsTrId("office-document-locked-hint")
        case "too-old":
            //% "Save it in a newer format on a computer to open it here"
            return qsTrId("office-document-too-old-hint")
        case "out-of-reach":
            //% "Move the file to Documents, Downloads or a memory card"
            return qsTrId("office-document-out-of-reach-hint")
        case "missing":
            //% "It was moved, renamed or deleted"
            return qsTrId("office-document-missing-hint")
        case "card-out":
            //% "Insert the card and open the file again"
            return qsTrId("office-document-card-out-hint")
        case "memory":
            //% "Close Alcedo before you open another document"
            return qsTrId("office-document-memory-hint")
        case "lost":
            //% "The file is as you last saved it. If it can't be opened again, close Alcedo first."
            return qsTrId("office-document-lost-hint")
        case "kept":
            //% "Your unsaved changes are kept as they were a moment ago. Close Alcedo, then open the file again."
            return qsTrId("office-document-kept-hint")
        case "draft":
            //% "To open the file as you last saved it, hold it in the list and discard the changes."
            return qsTrId("office-document-draft-hint")
        case "damaged":
            //% "The file is damaged, or made in a way Alcedo doesn't know"
            return qsTrId("office-document-damaged-hint")
        default:
            return ""
        }
    }

    function attachContents() {
        if (contents || status !== PageStatus.Active || !shown || !body.item || file.kind !== "text")
            return
        contents = pageStack.pushAttached(Qt.resolvedUrl("ContentsPage.qml"), { fileName: fileName, text: body.item })
        contents.chosen.connect(function(index) {
            body.item.goToTitle(index)
            pageStack.navigateBack()
        })
    }

    function search(words) {
        if (body.item.makeRoom())
            bar.begin(words.split("\n")[0].trim(), body.item.searchFrom())
    }

    function saveAndLeave() {
        if (enterTyped())
            saver.saveAndLeave()
    }

    function enterTyped() {
        return !body.item || !body.item.commit || body.item.commit()
    }

    function begin() {
        if (!fresh || status !== PageStatus.Active || !body.item)
            return
        fresh = false
        if (file.kind === "text")
            body.item.write({ x: 0, y: 0 })
    }

    function lendTyped() {
        return !body.item || !body.item.lendOut || body.item.lendOut()
    }

    function share() {
        if (!lendTyped())
            return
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
        question.accepted.connect(function() {
            enterTyped()
            saver.saveAndShare()
        })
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
            //% "Not shared: file changed or deleted"
            Notices.show(qsTrId("office-share-gone"), Notice.Long)
    }

    function saveCopy() {
        if (!lendTyped())
            return
        var dialog = pageStack.push(Qt.resolvedUrl("CopyDialog.qml"), { path: path, unsaved: file.unsaved })
        dialog.chosen.connect(saver.saveCopy)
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
        if (!body.item || file.unsaved && !file.drafting)
            return
        var at = body.item.position()
        file.picture(at.page, at.x, at.y, body.width / body.item.zoom)
    }

    function takeOver() {
        if (!halfTyped || !body.item.commit())
            return false
        leave()
        return file.drafting
    }

    function goAway() {
        if (halfTyped)
            body.item.lend()
        leave()
    }

    function dropHalfTyped() {
        body.item.cancel()
        leave()
    }

    function warn() {
        if (!warningDue || !Qt.application.active || status !== PageStatus.Active)
            return
        undrafted = false
        //% "Can't keep your changes. Save them now."
        Notices.show(qsTrId("office-document-undrafted"), Notice.Long)
    }

    function recall() {
        var at = file.recall()
        if (at.page !== undefined)
            body.item.moveTo(at.page, at.x, at.y)
        remember()
    }

    allowedOrientations: Orientation.All
    backNavigation: !(body.item && body.item.dragging) && !saver.busy
    onShownChanged: attachContents()

    onOrientationTransitionRunningChanged: {
        if (orientationTransitionRunning && file.kind === "text" && body.item)
            body.item.turning()
    }

    onStatusChanged: {
        if (status === PageStatus.Deactivating)
            leave()
        else if (status === PageStatus.Active && body.item && body.item.wake)
            body.item.wake()
        attachContents()
        begin()
        warn()
    }
    onFailedChanged: {
        if (failed && (status === PageStatus.Deactivating || status === PageStatus.Inactive))
            Notices.show(problem(file.problem), Notice.Long)
    }

    Connections {
        target: Qt.application
        onActiveChanged: {
            if (Qt.application.active)
                documentPage.warn()
            else
                documentPage.goAway()
        }
        onAboutToQuit: documentPage.goAway()
    }

    Document {
        id: file

        layoutWidth: Math.max(documentPage.leastTextWidth, documentPage.width / documentPage.textZoom)
        onChecked: documentPage.shareChecked(asRead)
        onSaved: {
            if (problem)
                return
            documentPage.undrafted = false
            documentPage.remember()
        }
        onOutdated: {
            //% "The file has changed. This is your version."
            Notices.show(qsTrId("office-document-outdated"), Notice.Long)
        }
        onUndrafted: {
            documentPage.undrafted = true
            documentPage.warn()
        }
    }
    Finder {
        id: searcher

        document: file.number
        revision: file.revision
    }
    Saving {
        id: saver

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
            running: saver.away && file.saving
            //% "Saving document"
            text: qsTrId("office-document-saving")
        }
        ViewPlaceholder {
            objectName: "problem"
            enabled: documentPage.failed
            text: documentPage.failed ? documentPage.problem(documentPage.trouble) : ""
            hintText: documentPage.failed ? documentPage.hint(documentPage.trouble) : ""
        }
    }

    Component {
        id: textBody

        TextBody {
            document: file
            finder: searcher
            front: documentPage.status === PageStatus.Active
            title: documentPage.fileName
            wide: documentPage.isLandscape
            leastPageWidth: documentPage.leastTextWidth
            textZoom: documentPage.textZoom
            onZoomed: documentPage.textZoom = to
        }
    }
    Component {
        id: sheetBody

        SheetBody {
            document: file
            finder: searcher
            front: documentPage.status === PageStatus.Active
            title: documentPage.fileName
            turned: documentPage.isLandscape
        }
    }
    Component {
        id: slidesBody

        SlidesBody {
            document: file
            finder: searcher
            front: documentPage.status === PageStatus.Active
            title: documentPage.fileName
            turned: documentPage.isLandscape
        }
    }

    Binding {
        target: documentPage
        property: "forwardNavigation"
        value: false
        when: !!body.item && body.item.dragging || !documentPage.shown
    }
    Loader {
        id: body

        objectName: "body"
        anchors {
            fill: parent
            bottomMargin: bar.height
        }
        active: documentPage.ready
        visible: documentPage.shown
        sourceComponent: ({ text: textBody, sheet: sheetBody, slides: slidesBody })[file.kind]
        onLoaded: {
            documentPage.recall()
            documentPage.attachContents()
            documentPage.begin()
        }
    }
    Binding {
        target: body.item
        property: "searching"
        value: bar.open
    }
    Connections {
        target: body.item
        onSearchAsked: documentPage.search(words)
        onOccupiedChanged: {
            if (body.item.occupied)
                bar.close()
        }
    }
    SearchBar {
        id: bar

        objectName: "searchBar"
        anchors.bottom: parent.bottom
        width: parent.width
        finder: searcher
        kind: file.kind
        wide: documentPage.isLandscape
        away: !documentPage.shown
        nameOf: function(page) { return file.pageCount > 1 ? file.pageName(page) : "" }
    }
}
