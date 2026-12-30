// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

QtObject {
    readonly property string sheet: "<style>a { color: " + Theme.highlightColor + " }"
                                    + " .hit { background-color: " + Theme.rgba(Theme.highlightBackgroundColor, 1) + " }"
                                    + " .here { background-color: " + Theme.highlightColor + "; color: " + inverse + " }</style>"
    readonly property color inverse: Theme.colorScheme === Theme.LightOnDark ? "black" : "white"
}
