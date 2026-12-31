// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Column {
    id: note

    property string label
    property var paragraphs: []
    property var links: []
    property bool found
    readonly property var only: links.length === 1 ? links[0] : null
    readonly property string copied: !only ? "" : (only.kind === "mail" ? only.to : only.address) || ""
    readonly property bool beside: Math.max(open.wanted, copy.wanted) <= width / 2

    signal opened(var link)

    function placeOf(paragraph, share) {
        var text = texts.itemAt(paragraph)
        return text ? text.mapToItem(note, 0, text.height * share).y : 0
    }

    topPadding: Theme.paddingLarge
    bottomPadding: Theme.paddingMedium

    HitLook {
        id: look
    }
    Row {
        x: Theme.horizontalPageMargin
        width: parent.width - 2 * x
        spacing: Theme.paddingLarge

        Label {
            id: number

            objectName: "noteLabel"
            width: Math.min(implicitWidth, parent.width / 4)
            truncationMode: TruncationMode.Fade
            textFormat: Text.PlainText
            color: Theme.highlightColor
            text: note.label
        }
        Column {
            width: parent.width - parent.spacing - number.width
            spacing: Theme.paddingMedium

            Repeater {
                id: texts

                model: note.paragraphs

                Label {
                    objectName: "noteText"
                    width: parent.width
                    wrapMode: Text.Wrap
                    textFormat: note.found ? Text.RichText : Text.StyledText
                    font.pixelSize: Theme.fontSizeSmall
                    linkColor: Theme.highlightColor
                    text: note.found ? look.sheet + modelData : modelData
                    onLinkActivated: note.opened(note.links[Number(link)])
                }
            }
        }
    }
    Row {
        objectName: "noteButtons"
        visible: !!note.only && !!note.only.address

        SideButton {
            id: open

            objectName: "noteOpen"
            width: note.width / 2
            beside: note.beside
            sign: "../icons/open.svg"
            //% "Open link"
            name: qsTrId("office-note-open")
            onClicked: note.opened(note.only)
        }
        SideButton {
            id: copy

            objectName: "noteCopy"
            width: note.width / 2
            visible: note.copied.length > 0
            beside: note.beside
            sign: "../icons/copy.svg"
            name: note.only && note.only.kind === "mail" ? qsTrId("office-link-copy-address") : qsTrId("office-link-copy")
            onClicked: Clipboard.text = note.copied
        }
    }
}
