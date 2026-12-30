// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Label {
    width: parent ? parent.width : 0
    visible: text !== ""
    truncationMode: TruncationMode.Fade
    textFormat: Text.PlainText
    font.pixelSize: Theme.fontSizeExtraSmall
}
