// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../files"

Dialog {
    id: dialog

    property string kind: "text"

    signal chosen(string path)

    function wanted() {
        switch (kind) {
        case "sheet":
            //% "New spreadsheet"
            return qsTrId("office-new-sheet-name")
        case "slides":
            //% "New presentation"
            return qsTrId("office-new-slides-name")
        default:
            //% "New text document"
            return qsTrId("office-new-text-name")
        }
    }

    allowedOrientations: Orientation.All
    canAccept: place.usable
    onAccepted: chosen(place.path())
    onStatusChanged: if (status === PageStatus.Active && !place.typed) place.edit()

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column

            width: parent.width
            spacing: Theme.paddingLarge

            DialogHeader {
                dialog: dialog
                //% "Create"
                acceptText: qsTrId("office-new-create")
            }
            Row {
                id: kinds

                readonly property real buttonWidth: (width - 2 * spacing) / 3

                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                spacing: Theme.paddingSmall

                KindButton {
                    objectName: "newText"
                    width: kinds.buttonWidth
                    kind: "text"
                    chosen: dialog.kind === kind
                    //% "Text"
                    text: qsTrId("office-new-text")
                    onClicked: dialog.kind = kind
                }
                KindButton {
                    objectName: "newSheet"
                    width: kinds.buttonWidth
                    kind: "sheet"
                    chosen: dialog.kind === kind
                    //% "Spreadsheet"
                    text: qsTrId("office-new-sheet")
                    onClicked: dialog.kind = kind
                }
                KindButton {
                    objectName: "newSlides"
                    width: kinds.buttonWidth
                    kind: "slides"
                    chosen: dialog.kind === kind
                    //% "Presentation"
                    text: qsTrId("office-new-slides")
                    onClicked: dialog.kind = kind
                }
            }
            PlaceFields {
                id: place

                objectName: "place"
                width: parent.width
                extension: Files.extensionOf(dialog.kind)
                wanted: dialog.wanted()
                onDone: dialog.accept()
            }
        }

        VerticalScrollDecorator { }
    }
}
