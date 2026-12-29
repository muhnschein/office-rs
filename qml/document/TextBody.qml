// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0

Item {
    id: body

    property Document document: Document { }
    property string title
    property real zoom
    readonly property alias writing: keys.focus
    readonly property bool selecting: document.writing && document.selecting
    readonly property bool dragging: startHandle.pressed || endHandle.pressed || caretHandle.pressed || touch.holding
    readonly property real band: Screen.height / Math.max(0.01, zoom)
    readonly property int firstBand: Math.floor(flick.contentY / Screen.height) - 1
    readonly property var marks: selecting && document.start && document.end
                                 ? document.marks(firstBand * band, (firstBand + 3) * band) : []
    readonly property var heldEnd: fixedEnd && isSame(document.start, fixedEnd) ? document.end : document.start
    property var fixedEnd
    property bool unfolding
    property bool seeking
    property string seen

    function isSame(one, other) {
        return one.x === other.x && one.y === other.y
    }

    function spot(px, py) {
        return { x: px / zoom, y: motion.toPaper(py) / zoom }
    }

    function tap(px, py) {
        if (motion.covers(py))
            return
        var at = spot(px, py)
        Qt.inputMethod.commit()
        document.tap(at.x, at.y)
        caretHandle.wanted = true
        write()
    }

    function hold(px, py) {
        if (motion.covers(py))
            return false
        var at = spot(px, py)
        rest()
        motion.close(py > motion.at)
        document.holdWord(at.x, at.y)
        return true
    }

    function follow(px, py) {
        var at = spot(px, py)
        if (touch.holding)
            document.stretch(at.x, at.y)
        else
            document.drag(at.x, at.y)
    }

    function pull(px, py) {
        follow(px, py)
        var y = py - flick.contentY
        scroller.px = px
        scroller.py = py
        scroller.speed = y < Theme.itemSizeLarge ? -1 : y > flick.height - Theme.itemSizeLarge ? 1 : 0
    }

    function grab(end) {
        rest()
        fixedEnd = end ? document.start : document.end
        document.grab(end)
    }

    function letGo() {
        scroller.speed = 0
        fixedEnd = undefined
        unfolding = true
        document.letGo()
    }

    function write() {
        motion.close()
        keys.forceActiveFocus()
        Qt.inputMethod.show()
    }

    function rest() {
        if (!writing)
            return
        Qt.inputMethod.commit()
        keys.focus = false
        Qt.inputMethod.hide()
    }

    function lowest() {
        var bottom = document.end.y + document.end.height
        return document.marks(document.end.y, bottom).reduce(function(lowest, area) {
            return Math.max(lowest, area.y + area.height)
        }, bottom)
    }

    function refold() {
        if (dragging || document.moving)
            return
        var wanted = unfolding
        unfolding = false
        if (!selecting) {
            motion.close()
            return
        }
        var cut = lowest() * zoom + Theme.paddingSmall
        if (wanted)
            motion.openAt(cut)
        else
            motion.moveTo(cut)
    }

    function reveal() {
        if (!writing && !seeking || document.moving || dragging || motion.moving)
            return
        seeking = false
        var box = selecting ? document.end : document.caret
        var top = motion.toView(box.y * zoom) - Theme.paddingMedium
        var bottom = motion.toView((box.y + box.height) * zoom) + Theme.itemSizeSmall
        var y = Math.min(top, Math.max(flick.contentY, bottom - flick.height))
        flick.contentY = Math.max(0, Math.min(y, flick.contentHeight - flick.height))
    }

    onDraggingChanged: {
        if (dragging)
            motion.close()
        else
            letGo()
    }

    Connections {
        target: body.document
        onStepped: {
            var now = body.document.lastStep + " " + body.document.revision
            body.refold()
            if (now !== body.seen) {
                body.seen = now
                body.reveal()
            }
            keys.refresh()
        }
        onLostWord: Qt.inputMethod.reset()
    }

    SilicaFlickable {
        objectName: "pulley"
        anchors.fill: parent
        contentWidth: width
        contentHeight: height

        SaveMenu { document: body.document }
        PageHeader {
            id: header

            objectName: "header"
            leftMargin: strip.shown ? strip.x + strip.width : Theme.horizontalPageMargin
            title: body.title
        }
        EditStrip {
            id: strip

            objectName: "strip"
            x: Theme.itemSizeSmall
            y: header.topMargin + (header.titleHeight - height) / 2
            document: body.document
            writing: body.writing
            onUsed: body.seeking = true
        }
        Paper {
            id: paper

            anchors.fill: flick
            document: body.document
            zoom: body.zoom
            viewY: flick.contentY
            gapAt: motion.at
            gapSize: motion.size
        }
        SilicaFlickable {
            id: flick

            objectName: "flick"
            anchors {
                top: header.bottom
                bottom: parent.bottom
            }
            width: parent.width
            clip: true
            contentHeight: paper.fullHeight + motion.reserved
            onHeightChanged: body.reveal()

            Item {
                id: space

                width: parent.width
                height: paper.fullHeight + motion.size

                Touch {
                    id: touch

                    property bool holding
                    property bool stretching
                    property point from

                    function hasMoved(x, y) {
                        var now = mapToItem(body, x, y)
                        return Math.max(Math.abs(now.x - from.x), Math.abs(now.y - from.y)) > Theme.startDragDistance
                    }

                    objectName: "touch"
                    anchors.fill: parent
                    preventStealing: holding
                    onTapped: body.tap(px, py)
                    onHeld: {
                        var now = mapToItem(body, px, py)
                        from = Qt.point(now.x, now.y)
                        stretching = false
                        holding = body.hold(px, py)
                    }
                    onPositionChanged: {
                        stretching = stretching || holding && hasMoved(mouse.x, mouse.y)
                        if (stretching)
                            body.pull(mouse.x, mouse.y)
                    }
                    onReleased: holding = false
                    onCanceled: holding = false
                }
                Areas {
                    objectName: "marks"
                    list: body.marks
                    zoom: body.zoom
                    motion: motion
                    color: Theme.rgba(Theme.highlightBackgroundColor, 0.35)
                }
                Areas {
                    objectName: "composed"
                    list: body.document.composed || []
                    zoom: body.zoom
                    motion: motion
                    lineWidth: Math.max(2, Theme.paddingSmall / 3)
                    color: Theme.highlightBackgroundColor
                }
                KeyTarget {
                    id: keys

                    readonly property var area: body.document.writing ? body.document.caret : null

                    objectName: "keys"
                    x: area ? area.x * body.zoom : 0
                    y: area ? motion.toView(area.y * body.zoom) : 0
                    width: Math.max(2, Theme.paddingSmall / 3)
                    height: area ? area.height * body.zoom : 0
                    document: body.document.number
                    active: body.document.writing
                    onTyped: caretHandle.wanted = false

                    Rectangle {
                        objectName: "caret"
                        anchors.fill: parent
                        visible: body.writing && !body.selecting
                        color: Theme.highlightBackgroundColor
                    }
                }
                Gap {
                    id: gap

                    objectName: "gap"
                    y: motion.at
                    width: parent.width
                    height: motion.size
                    visible: height > 0
                    onFullHeightChanged: motion.fullSize = fullHeight
                    Component.onCompleted: motion.fullSize = fullHeight

                    TextTools {
                        objectName: "tools"
                        width: parent.width
                        document: body.document
                        onWrite: body.write()
                    }
                }
                Handle {
                    id: caretHandle

                    property bool wanted

                    objectName: "caretHandle"
                    visible: pressed || wanted && body.writing && !body.selecting
                    space: space
                    motion: motion
                    zoom: body.zoom
                    area: keys.area
                    onPressed: {
                        Qt.inputMethod.commit()
                        body.document.grab(true)
                    }
                    onMovedTo: body.pull(px, py)
                }
                Handle {
                    id: startHandle

                    objectName: "startHandle"
                    above: true
                    visible: pressed || body.selecting
                    space: space
                    motion: motion
                    zoom: body.zoom
                    area: !body.selecting ? null : pressed ? body.heldEnd : endHandle.pressed ? body.fixedEnd : body.document.start
                    onPressed: body.grab(false)
                    onMovedTo: body.pull(px, py)
                }
                Handle {
                    id: endHandle

                    objectName: "endHandle"
                    height: motion.open ? gap.paperAbove + Theme.paddingSmall : Theme.itemSizeSmall
                    visible: pressed || body.selecting
                    space: space
                    motion: motion
                    zoom: body.zoom
                    area: !body.selecting ? null : pressed ? body.heldEnd : startHandle.pressed ? body.fixedEnd : body.document.end
                    onPressed: body.grab(true)
                    onMovedTo: body.pull(px, py)
                }
            }

            VerticalScrollDecorator { }
        }
    }

    GapMotion {
        id: motion

        objectName: "motion"
        flick: flick
        inset: Theme.itemSizeMedium
        room: Math.max(flick.height, (body.width > Screen.width ? Screen.width : Screen.height) - header.height)
        paperHeight: paper.fullHeight
        onMovingChanged: body.reveal()
    }
    Timer {
        id: scroller

        property int speed
        property real px
        property real py

        interval: 16
        repeat: true
        running: speed !== 0
        onTriggered: {
            var y = Math.max(0, Math.min(flick.contentHeight - flick.height, flick.contentY + speed * Theme.paddingMedium))
            var moved = y - flick.contentY
            if (moved === 0) {
                speed = 0
                return
            }
            flick.contentY = y
            py += moved
            body.follow(px, py)
        }
    }
}
