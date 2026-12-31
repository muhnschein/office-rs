// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6

Repeater {
    id: areas

    property var list: []
    property real zoom
    property Item motion
    property real lineWidth
    property color color
    property int most
    property bool shown: true

    model: most
    onListChanged: most = list.length > 0 ? Math.max(most, list.length) : 0

    Rectangle {
        readonly property var area: areas.list[index]

        visible: !!area && areas.shown
        x: area ? area.x * areas.zoom : 0
        y: area ? areas.motion.toView(area.y * areas.zoom) + (areas.lineWidth > 0 ? area.height * areas.zoom - height : 0) : 0
        width: area ? area.width * areas.zoom : 0
        height: areas.lineWidth > 0 ? areas.lineWidth : area ? area.height * areas.zoom : 0
        color: areas.color
    }
}
