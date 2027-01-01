// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: row

    property alias name: label.text
    property alias note: explanation.text
    property alias font: label.font
    property alias number: numberLabel.text
    property bool current

    height: Math.max(note.length > 0 ? Theme.itemSizeMedium : Theme.itemSizeSmall, words.height + 2 * Theme.paddingMedium)
    highlighted: down || current

    Label {
        id: numberLabel

        objectName: "number"
        x: Theme.horizontalPageMargin
        y: words.y
        visible: text.length > 0
        color: row.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
    }
    Column {
        id: words

        x: Theme.horizontalPageMargin + (numberLabel.visible ? Math.max(numberLabel.width, Theme.iconSizeSmall) + Theme.paddingLarge : 0)
        width: parent.width - x - Theme.horizontalPageMargin
        anchors.verticalCenter: parent.verticalCenter

        Label {
            id: label

            objectName: "name"
            width: parent.width
            color: row.highlighted ? Theme.highlightColor : Theme.primaryColor
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
        Label {
            id: explanation

            objectName: "note"
            width: parent.width
            visible: text.length > 0
            font.pixelSize: Theme.fontSizeExtraSmall
            color: row.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
            wrapMode: Text.Wrap
        }
    }
}
