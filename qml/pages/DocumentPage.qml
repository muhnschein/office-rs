// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../document"

Page {
    id: documentPage

    property alias path: file.path
    property string fileName
    readonly property bool unsaved: file.unsaved || !!(body.item && body.item.pending)
    readonly property bool shown: ready && !saving.leaving
    readonly property bool ready: file.status === "ready"
    readonly property bool failed: file.status === "failed"
    readonly property real leastTextWidth: 144
    property real textZoom: Theme.fontSizeSmall / 11
    property Page contents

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
        case "damaged":
            //% "The file is damaged, or made in a way Kirjo doesn't know"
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

    function saveAndLeave() {
        if (!body.item || !body.item.commit || body.item.commit())
            saving.saveAndLeave()
    }

    function remember() {
        if (!body.item)
            return
        var at = body.item.position()
        file.remember(at.page, at.x, at.y)
    }

    function leave() {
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
    onShownChanged: attachContents()

    function search(words) {
        if (body.item.makeRoom())
            bar.begin(words.split("\n")[0].trim(), body.item.searchFrom())
    }

    onStatusChanged: {
        if (status === PageStatus.Deactivating)
            leave()
        attachContents()
        if (status === PageStatus.Active && body.item && body.item.wake)
            body.item.wake()
    }

    Connections {
        target: Qt.application
        onActiveChanged: {
            if (!Qt.application.active)
                documentPage.leave()
        }
    }

    Document {
        id: file

        layoutWidth: Math.max(documentPage.leastTextWidth, documentPage.width / documentPage.textZoom)
        onSaved: if (!problem) documentPage.leave()
    }
    Finder {
        id: searcher

        document: file.number
        revision: file.revision
    }
    Saving {
        id: saving

        objectName: "saving"
        document: file
        page: documentPage
        fileName: documentPage.fileName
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
            running: saving.leaving && file.saving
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
            finder: searcher
            title: documentPage.fileName
            leastPageWidth: documentPage.leastTextWidth
            onZoomed: documentPage.textZoom = to
        }
    }
    Component {
        id: sheetBody

        SheetBody {
            document: file
            finder: searcher
            title: documentPage.fileName
            wide: documentPage.isLandscape
        }
    }
    Component {
        id: slidesBody

        SlidesBody {
            document: file
            finder: searcher
            front: documentPage.status === PageStatus.Active
            title: documentPage.fileName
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
        }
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
