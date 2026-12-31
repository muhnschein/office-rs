// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Rectangle {
    property var area
    property real zoom
    property var toView

    visible: !!area
    x: visible ? area.x * zoom : 0
    y: visible ? toView(area.y * zoom) : 0
    width: visible ? area.width * zoom : 0
    height: visible ? area.height * zoom : 0
    color: "transparent"
    border.width: Math.max(2, Math.round(Theme.paddingSmall / 3))
}
