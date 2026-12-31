// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Dialog {
    id: question

    property string fileName
    property var lost: []
    property bool saving

    function words(kind, count) {
        switch (kind) {
        case "text":
            //% "%n letters of text"
            return qsTrId("office-lost-text", count)
        case "cells":
            //% "%n cells"
            return qsTrId("office-lost-cells", count)
        case "pictures":
            //% "%n pictures"
            return qsTrId("office-lost-pictures", count)
        case "drawings":
            //% "%n drawings"
            return qsTrId("office-lost-drawings", count)
        case "charts":
            //% "%n charts"
            return qsTrId("office-lost-charts", count)
        case "diagrams":
            //% "%n diagrams"
            return qsTrId("office-lost-diagrams", count)
        case "embedded":
            //% "%n files inside the document"
            return qsTrId("office-lost-embedded", count)
        case "macros":
            //% "%n sets of macros"
            return qsTrId("office-lost-macros", count)
        case "controls":
            //% "%n buttons or other controls"
            return qsTrId("office-lost-controls", count)
        case "media":
            //% "%n sounds or videos"
            return qsTrId("office-lost-media", count)
        case "comments":
            //% "%n comments"
            return qsTrId("office-lost-comments", count)
        case "tracked-changes":
            //% "%n tracked changes"
            return qsTrId("office-lost-tracked-changes", count)
        case "notes":
            //% "%n footnotes or endnotes"
            return qsTrId("office-lost-notes", count)
        case "fields":
            //% "%n fields"
            return qsTrId("office-lost-fields", count)
        case "equations":
            //% "%n equations"
            return qsTrId("office-lost-equations", count)
        case "content-controls":
            //% "%n form fields"
            return qsTrId("office-lost-content-controls", count)
        case "links":
            //% "%n links"
            return qsTrId("office-lost-links", count)
        case "bookmarks":
            //% "%n bookmarks"
            return qsTrId("office-lost-bookmarks", count)
        case "animations":
            //% "%n animations"
            return qsTrId("office-lost-animations", count)
        case "transitions":
            //% "%n slide transitions"
            return qsTrId("office-lost-transitions", count)
        case "format-rules":
            //% "%n rules for colours in cells"
            return qsTrId("office-lost-format-rules", count)
        case "validations":
            //% "%n rules for what cells accept"
            return qsTrId("office-lost-validations", count)
        case "names":
            //% "%n named cells"
            return qsTrId("office-lost-names", count)
        case "pivot-tables":
            //% "%n pivot tables"
            return qsTrId("office-lost-pivot-tables", count)
        case "signatures":
            //% "%n digital signatures"
            return qsTrId("office-lost-signatures", count)
        case "properties":
            //% "%n document properties"
            return qsTrId("office-lost-properties", count)
        case "parts":
            //% "%n pictures, notes or other parts"
            return qsTrId("office-lost-parts", count)
        case "formatting":
            //% "Some formatting"
            return qsTrId("office-lost-formatting")
        default:
            //% "Possibly some formatting, pictures or notes"
            return qsTrId("office-lost-unknown")
        }
    }

    allowedOrientations: Orientation.All

    SilicaListView {
        id: list

        objectName: "losses"
        anchors.fill: parent
        model: question.lost
        header: Column {
            width: list.width

            DialogHeader {
                objectName: "header"
                dialog: question
                //% "Lose parts of the document?"
                title: qsTrId("office-lossy-title")
                //% "Save anyway"
                acceptText: qsTrId("office-lossy-accept")
                //% "Cancel"
                cancelText: qsTrId("office-replace-cancel")
            }
            Label {
                objectName: "explanation"
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                bottomPadding: Theme.paddingLarge
                wrapMode: Text.Wrap
                color: Theme.highlightColor
                //% "Alcedo can't keep everything in %1. The saved file would no longer have:"
                text: qsTrId("office-lossy-text").arg(question.fileName)
            }
        }
        delegate: Label {
            x: Theme.horizontalPageMargin
            width: list.width - 2 * x
            topPadding: Theme.paddingMedium
            bottomPadding: Theme.paddingMedium
            wrapMode: Text.Wrap
            text: question.words(modelData.kind, modelData.count)
        }

        VerticalScrollDecorator { }
    }
}
