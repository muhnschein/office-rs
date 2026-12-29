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
    readonly property real inSight: zoom > 0 ? (upright ? height : width) / zoom : 0
    readonly property real chunk: Math.pow(2, Math.ceil(Math.log(Math.max(1, inSight / 4)) / Math.LN2))
    readonly property real paperView: view < gapAt ? view : Math.max(gapAt, view - gapSize)
    readonly property int first: zoom > 0 ? Math.floor(paperView / zoom / chunk) : 0
    readonly property int last: zoom > 0 ? Math.ceil((paperView / zoom + inSight) / chunk) : 0
    readonly property bool scaled: zoom > 0
    readonly property var lines: linesBetween && scaled ? linesBetween(first * chunk, last * chunk) : []

    clip: true
    onLinesChanged: {
        while (labels.count < lines.length)
            labels.append({ used: true })
    }

    ListModel {
        id: labels
    }

    Repeater {
        model: labels

        Text {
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
            font.family: Theme.fontFamily
            font.pixelSize: Math.max(1, Math.min(Theme.fontSizeExtraSmall, Math.round(names.zoom * 14)))
            color: text === names.current ? Theme.highlightColor : Theme.secondaryColor
            text: line ? line.name : ""
        }
    }
}
