// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property bool timed
    property int row: -1
    property int column: -1
    readonly property real unit: width / 400
    readonly property real cellWidth: 100 * unit
    readonly property real cellHeight: 40 * unit
    readonly property int columns: 26
    readonly property int rows: 60

    function pick(pickedRow, pickedColumn) {
        row = pickedRow
        column = pickedColumn
        motion.openAt((row + 1) * cellHeight, String.fromCharCode(65 + column) + (row + 1))
    }

    function drop() {
        motion.close()
        row = -1
    }

    allowedOrientations: Orientation.Portrait
    onStatusChanged: {
        console.log("PROTO sheet status " + status)
        if (status === PageStatus.Active && timed)
            runner.start()
    }

    MouseArea {
        id: head

        width: parent.width
        height: header.height
        onPressedChanged: console.log("PROTO head pressed " + pressed + " at " + grid.contentX)

        PageHeader {
            id: header

            title: "Club budget 2027"
            description: "Costs"
        }
    }
    Item {
        id: letters

        x: numbers.width
        anchors.top: head.bottom
        width: grid.width
        height: 32 * page.unit
        clip: true

        Row {
            x: -grid.contentX

            Repeater {
                model: page.columns

                Label {
                    width: page.cellWidth
                    height: letters.height
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    font.pixelSize: Theme.fontSizeSmall
                    color: index === page.column && page.row >= 0 ? Theme.highlightColor : Theme.secondaryColor
                    text: String.fromCharCode(65 + index)
                }
            }
        }
    }
    Item {
        id: numbers

        anchors {
            top: letters.bottom
            bottom: parent.bottom
        }
        width: 40 * page.unit
        clip: true

        Repeater {
            model: page.rows

            Label {
                readonly property real place: index * page.cellHeight

                y: place - grid.contentY + (place >= split.cut ? split.gap : 0)
                width: numbers.width
                height: page.cellHeight
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                font.pixelSize: Theme.fontSizeSmall
                color: index === page.row ? Theme.highlightColor : Theme.secondaryColor
                text: index + 1
            }
        }
    }
    SilicaFlickable {
        id: grid

        readonly property bool atFirstColumn: contentX <= 0
        readonly property real lockDistance: Theme.startDragDistance
        readonly property real lockSlope: 0.45
        property real startX
        property real startY
        property real seenY
        property int locked: Flickable.HorizontalAndVerticalFlick

        function lock(x, y) {
            if (!dragging || locked !== Flickable.HorizontalAndVerticalFlick)
                return
            var across = Math.abs(x - startX)
            var down = Math.abs(y - startY)
            if (Math.max(across, down) < lockDistance)
                return
            if (across < down * lockSlope) {
                locked = Flickable.VerticalFlick
                contentX = startX
            } else if (down < across * lockSlope) {
                locked = Flickable.HorizontalFlick
            }
        }

        anchors {
            left: numbers.right
            right: parent.right
            top: letters.bottom
            bottom: parent.bottom
        }
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: atFirstColumn && !moving && !touch.leftwards ? Flickable.VerticalFlick : locked
        pixelAligned: true
        contentWidth: page.columns * page.cellWidth
        contentHeight: split.fullHeight + motion.reserved
        onContentXChanged: lock(contentX, contentY)
        onContentYChanged: {
            lock(contentX, seenY)
            seenY = contentY
        }
        onDraggingChanged: {
            console.log("PROTO sheet drag " + dragging + " at " + contentX + " " + contentY)
            startX = contentX
            startY = contentY
        }
        onMovementEnded: {
            touch.leftwards = false
            console.log("PROTO sheet rests at " + contentX + " " + contentY)
        }

        SplitTiles {
            id: split

            width: grid.contentWidth
            height: fullHeight + split.gap
            prefix: "sheet"
            grid: true
            columns: 7
            rows: 6
            tileSize: 400 * page.unit
            lastWidth: 200 * page.unit
            viewX: grid.contentX
            viewY: grid.contentY
            viewWidth: grid.width
            viewHeight: grid.height

            MouseArea {
                id: touch

                property real pressX
                property bool leftwards

                anchors.fill: parent
                onPressed: {
                    grid.locked = Flickable.HorizontalAndVerticalFlick
                    leftwards = false
                    pressX = mouse.x
                }
                onPositionChanged: leftwards = mouse.x < pressX
                onClicked: {
                    var row = Math.floor(split.toDocument(mouse.y) / page.cellHeight)
                    var column = Math.floor(mouse.x / page.cellWidth)
                    if (row === page.row && column === page.column) {
                        page.drop()
                        return
                    }
                    page.pick(row, column)
                }
            }
            Rectangle {
                visible: page.row >= 0
                x: page.column * page.cellWidth
                y: split.toPage(page.row * page.cellHeight)
                width: page.cellWidth
                height: page.cellHeight
                color: Theme.rgba(Theme.highlightBackgroundColor, 0.35)
            }
            Gap {
                id: gap

                x: grid.contentX
                y: split.cut
                width: grid.width
                height: split.gap
                visible: split.gap > 0
            }
        }
    }
    GapMotion {
        id: motion

        flick: grid
        split: split
        gap: gap
        label: "sheet"
    }
    Timer {
        id: runner

        property int round: -1
        property int step: 2

        interval: [700, 700, 500][step]
        repeat: true
        onTriggered: {
            step = (step + 1) % 3
            if (step === 0) {
                round += 1
                if (round === 18) {
                    stop()
                    grid.contentX = 0
                    console.log("PROTO run done")
                    return
                }
                motion.label = "sheet round " + round
                grid.contentX = (round % 6) * 370 * page.unit
                grid.contentY = (round % 5) * 260 * page.unit
            } else if (step === 1) {
                page.pick(Math.floor((grid.contentY + grid.height * [0.3, 0.55, 0.85][round % 3]) / page.cellHeight),
                          Math.floor(grid.contentX / page.cellWidth) + 1)
            } else {
                page.drop()
            }
        }
    }
}
