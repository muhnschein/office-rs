// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "Data.js" as Data

Page {
    id: page

    property bool timed
    property int first: -1
    property int last: -1
    readonly property real unit: width / 1080
    readonly property bool dragging: startHandle.held || endHandle.held

    function box(index) {
        var w = Data.words[index]
        return { x: w[0] * unit, y: w[1] * unit, width: w[2] * unit, height: w[3] * unit, bottom: w[4] * unit }
    }

    function nearest(px, py) {
        var best = 0
        var least = Infinity
        for (var i = 0; i < Data.words.length; ++i) {
            var b = box(i)
            var dx = px < b.x ? b.x - px : Math.max(0, px - b.x - b.width)
            var dy = py < b.y ? b.y - py : Math.max(0, py - b.y - b.height)
            var distance = dx + 8 * dy
            if (distance < least) {
                least = distance
                best = i
            }
        }
        return best
    }

    function marks() {
        var rects = []
        for (var i = first; i >= 0 && i <= last; ++i) {
            var b = box(i)
            var line = rects[rects.length - 1]
            if (line && Math.abs(line.y - b.y) < 2 && b.x > line.x)
                line.width = b.x + b.width - line.x
            else
                rects.push(b)
        }
        return rects
    }

    function select(from, to) {
        first = Math.min(from, to)
        last = Math.max(from, to)
    }

    function openGap() {
        motion.openAt(box(last).bottom + 5 * unit, "")
    }

    function drop() {
        motion.close()
        first = -1
        last = -1
    }

    allowedOrientations: Orientation.Portrait
    backNavigation: !dragging
    onDraggingChanged: {
        console.log("PROTO dragging " + dragging)
        if (dragging)
            motion.close()
        else
            openGap()
    }
    onStatusChanged: {
        console.log("PROTO page status " + status)
        if (status === PageStatus.Active && timed)
            runner.start()
    }

    SilicaFlickable {
        id: flick

        anchors.fill: parent
        contentHeight: header.height + split.fullHeight + motion.reserved
        onMovementEnded: console.log("PROTO scrolled to " + contentY)

        PullDownMenu {
            MenuItem { text: "Undo" }
        }
        PageHeader {
            id: header

            title: "Jetty plan.docx"
        }
        SplitTiles {
            id: split

            y: header.height
            width: parent.width
            height: fullHeight + split.gap
            prefix: "page"
            rows: Data.tiles
            tileSize: page.width
            viewY: flick.contentY - y
            viewWidth: page.width
            viewHeight: flick.height

            MouseArea {
                anchors.fill: parent
                onClicked: page.drop()
                onPressAndHold: {
                    var at = page.nearest(mouse.x, split.toDocument(mouse.y))
                    console.log("PROTO hold word " + at)
                    page.select(at, at)
                    page.openGap()
                }
            }
            Repeater {
                model: page.marks()

                Rectangle {
                    x: modelData.x
                    y: split.toPage(modelData.y)
                    width: modelData.width
                    height: modelData.height
                    color: Theme.rgba(Theme.highlightBackgroundColor, 0.35)
                }
            }
            Gap {
                id: gap

                y: split.cut
                width: parent.width
                height: split.gap
                visible: split.gap > 0
            }
            Handle {
                id: startHandle

                readonly property var at: page.first < 0 ? null : page.box(page.first)

                space: split
                above: true
                visible: !!at
                x: at ? at.x - width / 2 : 0
                y: at ? split.toPage(at.y) - height : 0
                onMovedTo: page.select(Math.min(page.nearest(px, py), page.last), page.last)
            }
            Handle {
                id: endHandle

                readonly property var at: page.last < 0 ? null : page.box(page.last)

                space: split
                visible: !!at
                x: at ? at.x + at.width - width / 2 : 0
                y: at ? split.toPage(at.y) + at.height : 0
                onMovedTo: page.select(page.first, Math.max(page.nearest(px, py), page.first))
            }
        }
    }
    GapMotion {
        id: motion

        flick: flick
        split: split
        gap: gap
        offset: header.height
        label: "hand"
    }
    Timer {
        id: runner

        readonly property var heights: [0.3, 0.55, 0.85]
        property int round: -1
        property int step: 2

        interval: [700, 700, 500][step]
        repeat: true
        onTriggered: {
            step = (step + 1) % 3
            if (step === 0) {
                round += 1
                if (round === 36) {
                    stop()
                    console.log("PROTO run done")
                    return
                }
                gap.lateTools = round >= 18
                motion.label = "round " + round + (gap.lateTools ? " late " : " ready ") + heights[round % 3]
                flick.contentY = (0.4 + round % 18) * page.width
            } else if (step === 1) {
                var at = page.nearest(page.width / 3, flick.contentY + flick.height * heights[round % 3] - header.height)
                page.select(at, at + 2)
                page.openGap()
            } else {
                page.drop()
            }
        }
    }
}
