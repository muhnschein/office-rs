// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: entry

    property alias label: title.text
    property alias description: details.text

    height: lines.height + 2 * Theme.paddingMedium

    Column {
        id: lines

        anchors.verticalCenter: parent.verticalCenter
        x: Theme.horizontalPageMargin
        width: parent.width - 2 * Theme.horizontalPageMargin

        Label {
            id: title

            width: parent.width
            truncationMode: TruncationMode.Fade
            highlighted: entry.highlighted
        }
        Label {
            id: details

            width: parent.width
            bottomPadding: Theme.paddingMedium
            wrapMode: Text.Wrap
            font.pixelSize: Theme.fontSizeExtraSmall
            color: entry.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
        }
    }
}
