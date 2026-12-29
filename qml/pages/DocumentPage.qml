// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0

Page {
    id: page

    property string fileName

    function notYet(kind) {
        switch (kind) {
        case "text":
            //% "Text documents can't be shown yet"
            return qsTrId("office-document-text-not-yet")
        case "sheet":
            //% "Spreadsheets can't be shown yet"
            return qsTrId("office-document-sheet-not-yet")
        case "slides":
            //% "Presentations can't be shown yet"
            return qsTrId("office-document-slides-not-yet")
        default:
            //% "This is not a document office-rs knows"
            return qsTrId("office-document-unknown")
        }
    }

    allowedOrientations: Orientation.All

    SilicaFlickable {
        anchors.fill: parent

        PageHeader {
            title: page.fileName
        }

        ViewPlaceholder {
            objectName: "notYet"
            enabled: true
            text: page.notYet(App.kindOf(page.fileName))
        }
    }
}
