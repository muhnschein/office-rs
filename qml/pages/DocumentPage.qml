// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../document"

Page {
    id: documentPage

    property alias path: file.path
    property string fileName
    readonly property bool ready: file.status === "ready"
    readonly property bool failed: file.status === "failed"
    readonly property string trouble: file.problem === "unreadable" && !App.reaches(path) ? "out-of-reach" : file.problem
    readonly property real leastTextWidth: 144
    property real textZoom: Theme.fontSizeSmall / 11

    function replaced() {
        return file.replaced()
    }

    function problem(name) {
        switch (name) {
        case "unknown":
            //% "This is not a document Kirjo knows"
            return qsTrId("office-document-unknown")
        case "unreadable":
            //% "This file can't be read"
            return qsTrId("office-document-unreadable")
        case "out-of-reach":
            //% "Kirjo isn't allowed to open files in this folder"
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
        default:
            //% "This document can't be opened"
            return qsTrId("office-document-damaged")
        }
    }

    function hint(name) {
        switch (name) {
        case "out-of-reach":
            //% "Move the file to Documents, Downloads or a memory card"
            return qsTrId("office-document-out-of-reach-hint")
        case "memory":
            //% "Close Kirjo before you open another document"
            return qsTrId("office-document-memory-hint")
        case "damaged":
            //% "The file is damaged, or made in a way Kirjo doesn't know"
            return qsTrId("office-document-damaged-hint")
        default:
            return ""
        }
    }

    allowedOrientations: Orientation.All
    backNavigation: !(body.item && body.item.dragging)

    Document {
        id: file

        layoutWidth: Math.max(documentPage.leastTextWidth, documentPage.width / documentPage.textZoom)
    }

    SilicaFlickable {
        anchors.fill: parent
        visible: !documentPage.ready

        PageHeader {
            title: documentPage.fileName
        }
        BusyLabel {
            objectName: "opening"
            running: file.status === "opening"
            //% "Opening document"
            text: qsTrId("office-document-opening")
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
        sourceComponent: ({ text: textBody, sheet: sheetBody, slides: slidesBody })[file.kind]
    }
}
