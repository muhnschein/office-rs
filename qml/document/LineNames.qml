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
    readonly property real chunk: 320
    readonly property int usual: upright ? 16 : 5
    readonly property real longest: Math.max(length, Screen.width, Screen.height)
    readonly property bool filling: filled < chunks.count
    property int filled
    readonly property real gapAt: cut * zoom
    readonly property real length: upright ? height : width
    readonly property real paperView: view < gapAt ? view : Math.max(gapAt, view - gapSize)
    readonly property int first: chunkAt(paperView - Theme.fontSizeExtraSmall)
    readonly property int last: chunkAt(paperView + length + Theme.fontSizeExtraSmall)
    readonly property real textScale: Math.min(1, zoom * 14 / Theme.fontSizeExtraSmall)

    function chunkAt(place) {
        return zoom > 0 ? Math.max(0, Math.floor(place / zoom / chunk)) : 0
    }

    function linesOf(number) {
        var from = number * chunk
        return linesBetween(from, from + chunk).filter(function(line) {
            var middle = line.start + line.size / 2
            return middle >= from && middle < from + chunk
        })
    }

    clip: true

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

                        visible: !!line && slot.near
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
