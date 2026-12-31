// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6

Item {
    id: sheet

    property var finder
    property FrozenPanes panes: FrozenPanes { }
    property Item paper
    property Item flick
    property Item motion
    property int page
    property real zoom: 1

    Repeater {
        model: sheet.finder && sheet.finder.active ? 4 : 0

        Item {
            id: part

            readonly property bool above: index % 2 === 1
            readonly property bool beside: index > 1
            readonly property real viewX: beside || !sheet.flick ? 0 : sheet.flick.contentX
            readonly property real viewY: above || !sheet.flick ? 0 : sheet.flick.contentY

            objectName: ["marksOnSheet", "marksInRows", "marksInColumns", "marksInCorner"][index]
            x: beside ? 0 : sheet.panes.columnsSolid
            y: above ? 0 : sheet.panes.rowsSolid
            width: beside ? sheet.panes.columnsSolid : sheet.width - x
            height: above ? sheet.panes.rowsSolid : sheet.height - y
            visible: width > 0 && height > 0
            clip: true

            SearchMarks {
                x: -part.viewX - part.x
                y: -part.viewY - part.y
                finder: sheet.finder
                page: sheet.page
                within: Qt.rect((Math.floor(part.viewX / sheet.width) - 1) * sheet.width / sheet.zoom,
                                (Math.floor(part.viewY / sheet.height) - 1) * sheet.height / sheet.zoom,
                                3 * sheet.width / sheet.zoom, 3 * sheet.height / sheet.zoom)
                zoom: sheet.zoom
                motion: sheet.motion
                paper: index === 0 ? sheet.paper : sheet.panes.papers[index - 1]
                shown: part.visible
                lined: 3
            }
        }
    }
}
