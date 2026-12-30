// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

Item {
    id: body

    property Document document: Document { }
    property string title
    readonly property int heldMark: 0
    property real leastPageWidth
    property int revision
    property real pageWidth
    readonly property real plainZoom: Theme.fontSizeSmall / 11
    property real textZoom: plainZoom
    readonly property real asked: Math.min(textZoom, width / Math.max(1, leastPageWidth))
    readonly property real zoom: stretching ? stretchedZoom : asked
    property bool stretching
    property real stretchedZoom
    property bool waiting
    property bool undrawn
    property real oldGapAt
    readonly property real shownGapAt: waiting ? oldGapAt * zoom : motion.at
    readonly property alias writing: keys.focus
    readonly property alias scrolling: scroller.running
    property bool editing
    property bool resting
    property bool warned
    property var heldSpot
    property real pulledFrom
    readonly property bool selecting: document.writing && document.selecting
    readonly property bool caretTools: (motion.open || motion.next >= 0) && tools.editing && !selecting
    readonly property bool pulling: startHandle.held || endHandle.held || caretHandle.held || touch.holding
    readonly property bool dragging: pulling || pinch.active
    readonly property real band: Screen.height / Math.max(0.01, zoom)
    readonly property int firstBand: Math.floor(flick.contentY / Screen.height) - 1
    readonly property var marks: selecting && document.start && document.end
                                 ? document.marks(firstBand * band, (firstBand + 3) * band) : []
    readonly property var heldEnd: fixedEnd && isSame(document.start, fixedEnd) ? document.end : document.start
    property var fixedEnd
    property bool unfolding
    property bool seeking
    property string seen
    property var topBefore
    readonly property real layoutWidth: document.layoutWidth

    signal zoomed(real to)

    function isSame(one, other) {
        return one.x === other.x && one.y === other.y
    }

    function spot(px, py) {
        return { x: px / zoom, y: motion.toPaper(py) / zoom }
    }

    function position() {
        return { page: 0, x: 0, y: motion.toPaper(flick.contentY) / zoom }
    }

    function show(y) {
        scrollTo(motion.toView(y * zoom))
    }

    function moveTo(page, x, y) {
        show(y)
        keep()
    }

    function keep() {
        document.keep(0, 0, topBefore === undefined ? position().y : topBefore)
    }

    function turning() {
        if (!stretching)
            topBefore = position().y
        else if (!pinch.active)
            pinch.hold(0, 0)
    }

    function scrolled() {
        if (stretching && !pinch.active)
            pinch.hold(width / 2, height / 2)
        if (stretching)
            return
        topBefore = undefined
        if (!arrived())
            keep()
    }

    function tap(px, py) {
        if (waiting || motion.covers(py))
            return
        write(spot(px, py))
    }

    function write(at) {
        warned = false
        Qt.inputMethod.commit()
        document.tap(at.x, at.y)
        caretHandle.wanted = true
        type()
    }

    function hold(px, py) {
        if (waiting || motion.covers(py))
            return false
        var at = spot(px, py)
        warned = false
        rest()
        tools.editing = editing
        motion.close(py > motion.at)
        pullFrom(py)
        document.holdWord(at.x, at.y)
        heldSpot = at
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
        scroller.speed = towardsEdge(y, y - pulledFrom)
    }

    function towardsEdge(y, travelled) {
        if (Math.abs(travelled) <= Theme.startDragDistance)
            return 0
        if (travelled < 0)
            return y < Theme.itemSizeLarge ? -1 : 0
        return y > flick.height - Theme.itemSizeLarge ? 1 : 0
    }

    function pullFrom(py) {
        pulledFrom = py - flick.contentY
        heldSpot = undefined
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

    function type() {
        motion.close()
        keys.forceActiveFocus()
        Qt.inputMethod.show()
    }

    function toggleTools() {
        if (motion.open) {
            type()
            return
        }
        warned = false
        rest()
        tools.editing = true
        motion.openAt(gapPlace())
    }

    function rest() {
        if (!writing)
            return
        resting = true
        Qt.inputMethod.commit()
        keys.focus = false
        resting = false
        Qt.inputMethod.hide()
    }

    function reason(problem) {
        if (problem === "other format") {
            //% "Kirjo can only change text documents saved as docx or odt"
            return qsTrId("office-text-other-format")
        }
        if (/protected|only comments|is limited|is locked/.test(problem)) {
            //% "This document is protected"
            return qsTrId("office-text-protected")
        }
        return ""
    }

    function refuse(problem) {
        var why = reason(problem)
        if (!why)
            return
        keys.focus = false
        Qt.inputMethod.hide()
        if (warned)
            return
        warned = true
        Notices.show(why, Notice.Long)
    }

    function holdsWord() {
        return selecting && !/^\s+$/.test(document.selectedText())
    }

    function lowest() {
        var end = selecting ? document.end : document.caret
        var bottom = end.y + end.height
        if (!selecting)
            return bottom
        return document.marks(document.end.y, bottom).reduce(function(lowest, area) {
            return Math.max(lowest, area.y + area.height)
        }, bottom)
    }

    function gapPlace() {
        return lowest() * zoom
    }

    function refold() {
        if (dragging || stretching || waiting || document.moving)
            return
        var wanted = unfolding
        var held = heldSpot
        unfolding = false
        if (wanted)
            heldSpot = undefined
        if (wanted && held && !holdsWord()) {
            write(held)
            return
        }
        if (!selecting && (writing || !caretTools)) {
            motion.close()
            return
        }
        var cut = gapPlace()
        if (wanted)
            motion.openAt(cut)
        else
            motion.moveTo(cut)
    }

    function reveal() {
        if (!writing && !seeking || document.moving || dragging || stretching || motion.moving)
            return
        seeking = false
        var box = selecting ? document.end : document.caret
        var top = motion.toView(box.y * zoom) - Theme.paddingMedium
        var bottom = motion.toView((box.y + box.height) * zoom) + Theme.itemSizeSmall
        var y = Math.min(top, Math.max(flick.contentY, bottom - flick.height))
        flick.contentY = Math.max(0, Math.min(y, flick.contentHeight - flick.height))
    }

    function arrived() {
        return Math.abs(pageWidth / document.layoutWidth - 1) < 0.001
    }

    function stamp(revision) {
        return document.lastStep + " " + revision
    }

    function wrapped(width, before) {
        pageWidth = width
        topBefore = undefined
        var place = document.kept()
        if (!stretching && !arrived() && pinch.held && place.y === undefined) {
            stretchedZoom = asked
            stretching = true
            pinch.seenAt = pinch.toContent(pinch.held).y - flick.contentY
        }
        var gapBefore = shownGapAt
        var viewBefore = stretching ? pinch.toContent(pinch.held).y - pinch.seenAt : flick.contentY
        oldGapAt = gapBefore / zoom
        waiting = !undrawn
        if (selecting || caretTools)
            motion.cut = gapPlace() / zoom
        if (!stretching) {
            if (place.y !== undefined)
                show(place.y)
            motion.show()
            oldGapAt = (gapBefore - viewBefore + flick.contentY) / zoom
            return
        }
        if (seen === stamp(before))
            seen = stamp(revision)
        var spot = document.marked(heldMark)
        if (spot.y !== undefined)
            pinch.held = spot
        flick.cancelFlick()
        scrollTo(pinch.toContent(pinch.held).y - pinch.seenAt)
        oldGapAt = (gapBefore - viewBefore + flick.contentY) / zoom
        if (!pinch.active && arrived())
            settle()
    }

    function scrollTo(y) {
        var end = Math.max(flick.height, Math.ceil(document.pageHeight(0) * zoom)) + motion.reserved - flick.height
        flick.contentY = Math.max(0, Math.min(end, Math.round(y)))
    }

    function settle() {
        stretching = false
        flick.contentX = 0
        refold()
    }

    onLayoutWidthChanged: if (!stretching) keep()
    onWaitingChanged: refold()
    onWritingChanged: editing = writing || resting
    onPullingChanged: {
        if (pulling)
            motion.close()
        else
            letGo()
    }
    Component.onCompleted: {
        revision = document.revision
        pageWidth = document.pageWidth(0)
    }

    Connections {
        target: body.document
        onRevisionChanged: {
            var before = body.revision
            var width = body.document.pageWidth(0)
            body.revision = body.document.revision
            if (body.revision !== before && width !== body.pageWidth)
                body.wrapped(width, before)
        }
        onStepped: {
            var now = body.stamp(body.document.revision)
            body.refold()
            if (now !== body.seen) {
                body.seen = now
                body.reveal()
            }
            keys.refresh()
        }
        onLostWord: Qt.inputMethod.reset()
        onUndrawn: {
            body.undrawn = true
            body.waiting = false
        }
        onAnswered: body.refuse(problem)
    }

    SilicaFlickable {
        objectName: "pulley"
        anchors.fill: parent
        interactive: !pinch.active
        contentWidth: width
        contentHeight: height

        SaveMenu { document: body.document }
        NotedHeader {
            id: header

            objectName: "header"
            leftMargin: strip.shown ? strip.x + strip.width : Theme.horizontalPageMargin
            title: body.title
            note: body.document.note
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

            objectName: "paper"
            anchors.fill: flick
            document: body.document
            zoom: body.zoom
            zooming: body.stretching
            wide: true
            leastHeight: flick.height
            viewX: flick.contentX
            viewY: flick.contentY
            gapAt: motion.at
            gapSize: motion.size
            shownGapAt: body.shownGapAt
            onWhole: {
                if (revision >= body.revision)
                    body.waiting = false
            }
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
            interactive: !pinch.active
            flickableDirection: Flickable.VerticalFlick
            contentWidth: body.stretching ? paper.fullWidth : width
            contentHeight: paper.fullHeight + motion.reserved
            onHeightChanged: body.reveal()
            onContentYChanged: if (moving) body.scrolled()

            Item {
                id: space

                width: flick.width
                height: paper.fullHeight + motion.size

                Touch {
                    id: touch

                    objectName: "touch"
                    anchors.fill: parent
                    onTapped: body.tap(px, py)
                    onHeld: holding = body.hold(px, py)
                    onDragged: body.pull(px, py)
                }
                Areas {
                    objectName: "marks"
                    shown: !body.waiting
                    list: body.marks
                    zoom: body.zoom
                    motion: motion
                    color: Theme.rgba(Theme.highlightBackgroundColor, 0.35)
                }
                Areas {
                    objectName: "composed"
                    shown: !body.waiting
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
                    onActiveFocusChanged: {
                        if (activeFocus && body.visible)
                            Qt.inputMethod.show()
                    }

                    Rectangle {
                        objectName: "caret"
                        anchors.fill: parent
                        visible: (body.writing || body.caretTools) && !body.selecting && !body.waiting
                        color: Theme.highlightBackgroundColor
                    }
                }
                Gap {
                    id: gap

                    objectName: "gap"
                    x: flick.contentX
                    y: body.shownGapAt
                    width: parent.width
                    height: motion.size
                    visible: height > 0
                    onFullHeightChanged: motion.fullSize = fullHeight
                    Component.onCompleted: motion.fullSize = fullHeight

                    TextTools {
                        id: tools

                        objectName: "tools"
                        width: parent.width
                        document: body.document
                        onWrite: body.type()
                    }
                }
                Handle {
                    id: caretHandle

                    property bool wanted

                    objectName: "caretHandle"
                    height: motion.open ? gap.paperAbove : Theme.itemSizeSmall
                    visible: held || body.caretTools || wanted && body.writing && !body.selecting
                    opacity: body.waiting ? 0 : 1
                    enabled: !body.waiting
                    space: space
                    motion: motion
                    zoom: body.zoom
                    area: keys.area
                    onTaken: {
                        Qt.inputMethod.commit()
                        body.pullFrom(py)
                        body.document.grab(true)
                    }
                    onHeldChanged: {
                        if (!held && !body.writing)
                            body.type()
                    }
                    onTapped: body.toggleTools()
                    onMissed: body.tap(px, py)
                    onMovedTo: body.pull(px, py)
                }
                Handle {
                    id: startHandle

                    objectName: "startHandle"
                    above: true
                    visible: held || body.selecting
                    opacity: body.waiting ? 0 : 1
                    enabled: !body.waiting
                    space: space
                    motion: motion
                    zoom: body.zoom
                    area: !body.selecting ? null : held ? body.heldEnd : endHandle.held ? body.fixedEnd : body.document.start
                    onTaken: {
                        body.pullFrom(py)
                        body.grab(false)
                    }
                    onMovedTo: body.pull(px, py)
                }
                Handle {
                    id: endHandle

                    objectName: "endHandle"
                    height: motion.open ? gap.paperAbove : Theme.itemSizeSmall
                    visible: held || body.selecting
                    opacity: body.waiting ? 0 : 1
                    enabled: !body.waiting
                    space: space
                    motion: motion
                    zoom: body.zoom
                    area: !body.selecting ? null : held ? body.heldEnd : startHandle.held ? body.fixedEnd : body.document.end
                    onTaken: {
                        body.pullFrom(py)
                        body.grab(true)
                    }
                    onMovedTo: body.pull(px, py)
                }
            }

            VerticalScrollDecorator { }
        }
        PinchZoom {
            id: pinch

            objectName: "pinch"
            anchors.fill: flick
            flick: flick
            floats: true
            zoom: body.zoom
            least: body.plainZoom * 0.6
            most: Math.min(body.plainZoom * 3, body.width / body.leastPageWidth)
            toPaper: body.spot
            toContent: function(spot) { return { x: spot.x * body.zoom, y: motion.toView(spot.y * body.zoom) } }
            onHeldChanged: if (held) body.document.mark(body.heldMark, 0, held.x, held.y)
            onActiveChanged: {
                if (!active)
                    return
                motion.arrive()
                body.heldSpot = undefined
                body.stretchedZoom = body.zoom
                body.stretching = true
            }
            onStretched: body.stretchedZoom = to
            onFinished: {
                body.zoomed(body.stretchedZoom)
                if (body.arrived())
                    body.settle()
            }
        }
    }

    GapMotion {
        id: motion

        objectName: "motion"
        flick: flick
        zoom: body.zoom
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
        running: speed !== 0 && body.pulling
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
