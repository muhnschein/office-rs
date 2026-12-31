// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

QtObject {
    readonly property color solid: Theme.rgba(Theme.highlightBackgroundColor, 1)
    readonly property color light: Theme.rgba(Theme.highlightBackgroundColor, 0.3)
    readonly property color ink: 0.299 * solid.r + 0.587 * solid.g + 0.114 * solid.b > 0.55 ? "black" : "white"
    readonly property string sheet: "<style>a { color: " + Theme.highlightColor + " }"
                                    + " .hit { background-color: " + light + " }"
                                    + " .here { background-color: " + solid + "; color: " + ink + " }</style>"
}
