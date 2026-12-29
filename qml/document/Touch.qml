// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

MouseArea {
    property real pressX
    property real pressY

    signal tapped(real px, real py)

    function release(px, py) {
        if (Math.max(Math.abs(px - pressX), Math.abs(py - pressY)) < Theme.startDragDistance)
            tapped(px, py)
    }

    onPressed: {
        pressX = mouse.x
        pressY = mouse.y
    }
    onClicked: release(mouse.x, mouse.y)
}
