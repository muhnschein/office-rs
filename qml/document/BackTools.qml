// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: back

    property string title

    height: Theme.itemSizeSmall
    Accessible.role: Accessible.Button
    Accessible.name: words.text

    Label {
        id: words

        objectName: "backWords"
        anchors.centerIn: parent
        width: Math.min(implicitWidth, parent.width - 2 * Theme.horizontalPageMargin)
        truncationMode: TruncationMode.Fade
        textFormat: Text.PlainText
        color: Theme.highlightColor
        text: back.title
              //% "Back to “%1”"
              ? qsTrId("office-link-back-to").arg(back.title)
              //% "Back"
              : qsTrId("office-link-back")
    }
}
