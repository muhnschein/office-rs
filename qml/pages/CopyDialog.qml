// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../files"

Dialog {
    id: dialog

    property string path
    property bool unsaved
    readonly property string fileName: path.split("/").pop()
    readonly property int dot: fileName.lastIndexOf(".")

    signal chosen(string path)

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
                //% "Save a copy"
                acceptText: qsTrId("office-copy-accept")
            }
            Label {
                objectName: "words"
                visible: dialog.unsaved
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                wrapMode: Text.Wrap
                color: Theme.highlightColor
                //% "Your changes go into the copy, not into %1."
                text: qsTrId("office-copy-unsaved").arg(dialog.fileName)
            }
            PlaceFields {
                id: place

                objectName: "place"
                width: parent.width
                folder: Files.folderOf(dialog.path) || StandardPaths.documents
                extension: dialog.fileName.slice(dialog.dot + 1)
                //% "%1 (copy)"
                wanted: qsTrId("office-copy-name").arg(dialog.fileName.slice(0, dialog.dot))
                onDone: dialog.accept()
            }
        }

        VerticalScrollDecorator { }
    }
}
