// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

HighlightImage {
    property string name
    property real size: Theme.iconSizeMedium
    readonly property bool themed: name.indexOf(":") >= 0

    source: themed || !name ? name : "../icons/" + name + ".svg"
    sourceSize.width: size
    sourceSize.height: size
    width: size
    height: size
    color: Theme.primaryColor
    highlightColor: Theme.highlightColor
}
