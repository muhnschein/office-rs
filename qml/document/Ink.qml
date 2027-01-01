// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

QtObject {
    property string text
    readonly property color letters: text.length > 0 ? text : "black"
    readonly property bool bright: 0.299 * letters.r + 0.587 * letters.g + 0.114 * letters.b > 0.7
    readonly property color color: bright ? Theme.lightPrimaryColor : Theme.darkPrimaryColor
    readonly property color wash: Theme.rgba(color, 0.3)
}
