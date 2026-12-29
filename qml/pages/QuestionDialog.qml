// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Dialog {
    id: question

    property alias title: header.title
    property alias acceptText: header.acceptText
    property alias cancelText: header.cancelText
    property alias text: words.text

    allowedOrientations: Orientation.All

    Column {
        width: parent.width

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
    }
}
