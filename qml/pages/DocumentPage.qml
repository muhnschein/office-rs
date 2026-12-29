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
    readonly property real textZoom: Theme.fontSizeSmall / 11
    readonly property real sheetZoom: Theme.fontSizeMedium / (11 * 96 / 72)

    function problem(name) {
        switch (name) {
        case "unknown":
            //% "This is not a document Kirjo knows"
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
        default:
            //% "This document can't be opened"
            return qsTrId("office-document-damaged")
        }
    }

    function hint(name) {
        switch (name) {
        case "unknown":
            //% "Kirjo opens texts, sheets and slides, such as docx, xlsx and pptx files"
            return qsTrId("office-document-unknown-hint")
        case "not-yet":
            //% "Save it as pptx in LibreOffice to open it here"
            return qsTrId("office-document-not-yet-hint")
        case "unreadable":
            //% "It may have been moved or deleted"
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

        layoutWidth: documentPage.width / documentPage.textZoom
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
            text: documentPage.failed ? documentPage.problem(file.problem) : ""
            hintText: documentPage.failed ? documentPage.hint(file.problem) : ""
        }
    }

    Component {
        id: textBody

        TextBody {
            document: file
            title: documentPage.fileName
            zoom: documentPage.textZoom
        }
    }
    Component {
        id: sheetBody

        SheetBody {
            document: file
            title: documentPage.fileName
            zoom: documentPage.sheetZoom
            turned: documentPage.isLandscape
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
