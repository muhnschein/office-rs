// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Column {
    id: notes

    property var paragraphs: []

    function placeOf(paragraph, share) {
        var text = texts.itemAt(paragraph)
        return text ? text.y + text.height * share : 0
    }

    spacing: Theme.paddingMedium
    bottomPadding: Theme.paddingLarge

    HitLook {
        id: look
    }
    Repeater {
        id: texts

        model: notes.paragraphs

        Label {
            objectName: "foundNote"
            x: Theme.horizontalPageMargin
            width: notes.width - 2 * x
            wrapMode: Text.Wrap
            textFormat: Text.RichText
            text: look.sheet + modelData
        }
    }
}
