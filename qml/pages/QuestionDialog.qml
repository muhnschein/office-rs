// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Dialog {
    id: question

    property alias title: header.title
    property alias acceptText: header.acceptText
    property alias cancelText: header.cancelText
    property alias text: words.text
    property alias otherText: other.text
    property bool saving

    signal otherChosen()

    allowedOrientations: Orientation.All

    Column {
        width: parent.width
        spacing: Theme.paddingLarge

        DialogHeader {
            id: header

            dialog: question
        }
        Label {
            id: words

            objectName: "words"
            x: Theme.horizontalPageMargin
            width: parent.width - 2 * x
            wrapMode: Text.Wrap
            color: Theme.highlightColor
        }
        Button {
            id: other

            objectName: "other"
            anchors.horizontalCenter: parent.horizontalCenter
            visible: text.length > 0
            onClicked: question.otherChosen()
        }
    }
}
