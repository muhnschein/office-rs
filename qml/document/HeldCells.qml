// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: held

    property var area
    property real zoom
    property var toView
    property real cut
    readonly property bool parted: !!area && area.y < cut && cut < area.y + area.height

    CellFrame {
        objectName: "heldAbove"
        area: held.parted ? Qt.rect(held.area.x, held.area.y, held.area.width, held.cut - held.area.y) : held.area
        zoom: held.zoom
        toView: held.toView
        color: Theme.rgba(Theme.highlightBackgroundColor, 0.35)
        border.width: 0
    }
    CellFrame {
        objectName: "heldBelow"
        area: held.parted ? Qt.rect(held.area.x, held.cut, held.area.width, held.area.y + held.area.height - held.cut) : undefined
        zoom: held.zoom
        toView: held.toView
        color: Theme.rgba(Theme.highlightBackgroundColor, 0.35)
        border.width: 0
    }
}
