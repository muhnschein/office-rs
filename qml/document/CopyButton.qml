// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

ToolButton {
    property string copied

    icon: "image://theme/icon-m-clipboard"
    //% "Copy"
    text: qsTrId("office-document-copy")
    onClicked: Clipboard.text = copied
}
