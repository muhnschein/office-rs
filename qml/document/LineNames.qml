// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: names

    property bool upright
    property real zoom
    property real view
    property real gapAt: Infinity
    property real gapSize
    property string current
    property var linesBetween
    readonly property real chunk: Math.max(1, (upright ? height : width) / 2)
    readonly property real paperView: view < gapAt ? view : Math.max(gapAt, view - gapSize)
    readonly property int first: Math.floor(paperView / chunk)
    readonly property var lines: linesBetween && zoom > 0 ? linesBetween(first * chunk / zoom, (first + 3) * chunk / zoom) : []
    property int most

    clip: true
    onLinesChanged: most = Math.max(most, lines.length)

    Repeater {
        model: names.most

        Label {
            readonly property var line: names.lines[index]
            readonly property real start: line ? line.start * names.zoom : 0
            readonly property real place: start - names.view + (start >= names.gapAt ? names.gapSize : 0)
            readonly property real size: line ? line.size * names.zoom : 0

            visible: !!line
            x: names.upright ? 0 : place
            y: names.upright ? place : 0
            width: names.upright ? names.width : size
            height: names.upright ? size : names.height
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: Theme.fontSizeExtraSmall
            color: text === names.current ? Theme.highlightColor : Theme.secondaryColor
            text: line ? line.name : ""
        }
    }
}
