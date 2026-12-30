// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: row

    property alias name: label.text
    property alias note: explanation.text
    property alias font: label.font
    property bool current

    height: note.length > 0 ? Theme.itemSizeMedium : Theme.itemSizeSmall
    highlighted: down || current

    Column {
        x: Theme.horizontalPageMargin
        width: parent.width - 2 * x
        anchors.verticalCenter: parent.verticalCenter

        Label {
            id: label

            width: parent.width
            color: row.highlighted ? Theme.highlightColor : Theme.primaryColor
            textFormat: Text.PlainText
            truncationMode: TruncationMode.Fade
        }
        Label {
            id: explanation

            objectName: "note"
            width: parent.width
            visible: text.length > 0
            font.pixelSize: Theme.fontSizeExtraSmall
            color: row.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
            truncationMode: TruncationMode.Fade
        }
    }
}
