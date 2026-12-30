// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: names

    property bool upright
    property real zoom
    property real leastZoom
    property real view
    property real cut: Infinity
    property real gapSize
    property string current
    property var linesBetween
    property bool unsettled
    property real from
    property real to
    readonly property real chunk: 320
    readonly property int usual: upright ? 16 : 5
    readonly property real longest: Math.max(length, Screen.width, Screen.height)
    readonly property bool filling: filled < chunks.count
    property int filled
    readonly property real gapAt: cut * zoom
    readonly property real length: upright ? height : width
    readonly property real paperView: view < gapAt ? view : Math.max(gapAt, view - gapSize)
    readonly property int first: Math.max(0, Math.floor(from / chunk))
    readonly property int last: Math.max(0, Math.floor(to / chunk))
    property string leftWide
    property string rightWide
    readonly property real textScale: Math.min(1, zoom * 14 / Theme.fontSizeExtraSmall)

    function settle() {
        if (unsettled || !(zoom > 0))
            return
        from = (paperView - Theme.fontSizeExtraSmall) / zoom
        to = (paperView + length + Theme.fontSizeExtraSmall) / zoom
    }

    function wideLine(place) {
        var line = linesBetween && zoom > 0 ? linesBetween(place, place)[0] : null
        return line && line.size * 2 > to - from ? line : null
    }

    function linesOf(number) {
        var from = number * chunk
        return linesBetween(from, from + chunk).filter(function(line) {
            var middle = line.start + line.size / 2
            return middle >= from && middle < from + chunk
        })
    }

    clip: true
    onPaperViewChanged: settle()
    onZoomChanged: settle()
    onLengthChanged: settle()
    onUnsettledChanged: settle()
    Component.onCompleted: settle()

    Item {
        objectName: "labels"
        x: names.upright ? 0 : -names.view
        y: names.upright ? -names.view : 0

        Repeater {
            id: chunks

            model: names.leastZoom > 0 ? Math.ceil(names.longest / names.leastZoom / names.chunk) + 2 : 0
            onModelChanged: names.filled = 0

            Item {
                id: slot

                readonly property int number: names.first + ((index - names.first) % chunks.count + chunks.count) % chunks.count
                readonly property bool near: number >= names.first && number <= names.last
                readonly property bool ready: (index < names.filled || near) && names.zoom > 0 && !!names.linesBetween
                readonly property int made: labels.count
                readonly property var lines: ready ? names.linesOf(number) : []

                function fill(count) {
                    while (labels.count < count)
                        labels.append({ used: true })
                }

                onLinesChanged: fill(lines.length)

                ListModel {
                    id: labels
                }
                Repeater {
                    model: labels

                    Text {
                        readonly property var line: slot.lines[index]
                        readonly property real middle: line ? line.start + line.size / 2 : 0
                        readonly property real below: middle >= names.cut ? names.gapSize : 0
                        readonly property real place: visible ? middle * names.zoom + below : 0

                        visible: !!line && slot.near && line.name !== names.leftWide && line.name !== names.rightWide
                        x: names.upright ? (names.width - width) / 2 : place - width / 2
                        y: names.upright ? place - height / 2 : (names.height - height) / 2
                        scale: visible ? names.textScale : 1
                        font.family: Theme.fontFamily
                        font.pixelSize: Theme.fontSizeExtraSmall
                        color: text === names.current ? Theme.highlightColor : Theme.secondaryColor
                        text: line ? line.name : ""
                    }
                }
            }
        }
    }
    Repeater {
        model: names.upright ? 0 : 2

        Text {
            readonly property real edge: Theme.fontSizeExtraSmall / names.zoom
            readonly property var wide: names.wideLine(index === 0 ? names.from + edge : names.to - edge)
            readonly property real middle: wide ? wide.start + wide.size / 2 : 0
            readonly property real start: wide ? wide.start * names.zoom - names.view : 0
            readonly property real end: wide ? start + wide.size * names.zoom : 0
            readonly property real inSight: Math.max(0, Math.min(names.width - width, (start + end - width) / 2))

            visible: !!wide && (index === 0 || text !== names.leftWide)
            x: Math.max(start, Math.min(end - width, inSight))
            y: (names.height - height) / 2
            scale: names.textScale
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontSizeExtraSmall
            color: text === names.current ? Theme.highlightColor : Theme.secondaryColor
            text: wide ? wide.name : ""
            onTextChanged: {
                if (index === 0)
                    names.leftWide = text
                else
                    names.rightWide = text
            }
        }
    }
    Timer {
        interval: 30
        repeat: true
        running: names.filling
        onTriggered: {
            var slot = chunks.itemAt(names.filled)
            slot.fill(Math.min(names.usual, slot.made + 4))
            if (slot.made >= names.usual)
                names.filled += 1
        }
    }
}
