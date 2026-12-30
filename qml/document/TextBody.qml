// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

Item {
    id: body

    property Document document: Document { }
    property string title
    readonly property int heldMark: 0
    readonly property int startMark: 1
    readonly property int endMark: 2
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
    property real oldGapAt
    readonly property real shownGapAt: waiting ? oldGapAt * zoom : motion.at
    property var from
    property var to
    property var topBefore
    readonly property real layoutWidth: document.layoutWidth
    readonly property var held: from && to ? document.place(0, from.x, from.y, to.x, to.y) : null
    readonly property var marks: held && held.areas ? held.areas : []
    readonly property var firstMark: marks.length > 0 ? marks[0] : null
    readonly property var lastMark: marks.length > 0 ? marks[marks.length - 1] : null
    readonly property bool handled: startHandle.pressed || endHandle.pressed
    readonly property bool handleDragged: startHandle.dragged || endHandle.dragged
    readonly property bool dragging: handled || pinch.active

    signal zoomed(real to)

    function spot(px, py) {
        return { x: px / zoom, y: motion.toPaper(py) / zoom }
    }

    function position() {
        var y = motion.toPaper(flick.contentY - header.height) / zoom
        return { page: 0, x: 0, y: Math.max(0, y) }
    }

    function show(y) {
        scrollTo(y > 0 ? header.height + motion.toView(y * zoom) : 0)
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

    function lineOf(y) {
        var best = Infinity
        for (var i = 0; i < marks.length; ++i) {
            var middle = marks[i].y + marks[i].height / 2
            if (Math.abs(middle - y) < Math.abs(best - y))
                best = middle
        }
        return best
    }

    function tap(py) {
        if (!waiting && !motion.covers(py))
            drop()
    }

    function hold(px, py) {
        if (waiting || motion.covers(py))
            return
        var at = spot(px, py)
        if (!document.place(0, at.x, at.y, at.x, at.y).text)
            return
        from = at
        to = at
        openGap()
    }

    function gapPlace() {
        return (lastMark.y + lastMark.height) * zoom + Theme.paddingSmall * Math.min(1, zoom / plainZoom)
    }

    function openGap() {
        motion.openAt(gapPlace())
    }

    function drop() {
        motion.close()
        from = undefined
        to = undefined
    }

    function moveOnly(start) {
        if (held && held.turned !== start) {
            var reached = held.reached
            to = from
            from = reached
        }
    }

    function placeGap() {
        if (lastMark && !handled && !stretching && !waiting)
            openGap()
    }

    function arrived() {
        return Math.abs(pageWidth / document.layoutWidth - 1) < 0.001
    }

    function wrapped(width) {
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
        var start = document.marked(startMark)
        var end = document.marked(endMark)
        if (held && start.y !== undefined && end.y !== undefined) {
            from = start
            to = end
            motion.cut = gapPlace() / zoom
        }
        oldGapAt = gapBefore / zoom
        waiting = true
        if (!stretching) {
            if (place.y !== undefined)
                show(place.y)
            oldGapAt = (gapBefore - viewBefore + flick.contentY) / zoom
            return
        }
        var spot = document.marked(heldMark)
        if (spot.y !== undefined)
            pinch.held = spot
        flick.cancelFlick()
        scrollTo(pinch.toContent(pinch.held).y - pinch.seenAt)
        oldGapAt = (gapBefore - viewBefore + flick.contentY) / zoom
        if (!pinch.active && arrived())
            rest()
    }

    function scrollTo(y) {
        var end = header.height + Math.ceil(document.pageHeight(0) * zoom) + motion.reserved - flick.height
        flick.contentY = Math.max(0, Math.min(end, Math.round(y)))
    }

    function rest() {
        stretching = false
        flick.contentX = 0
        placeGap()
    }

    onLayoutWidthChanged: if (!stretching) keep()
    onHandledChanged: if (!handled) released.start()
    onHandleDraggedChanged: if (handleDragged) motion.close()
    onWaitingChanged: placeGap()
    onMarksChanged: {
        if (marks.length === 0)
            return
        document.mark(startMark, 0, from.x, lineOf(from.y))
        document.mark(endMark, 0, to.x, lineOf(to.y))
    }
    Component.onCompleted: {
        revision = document.revision
        pageWidth = document.pageWidth(0)
    }

    Timer {
        id: released

        interval: 1
        onTriggered: body.placeGap()
    }

    Connections {
        target: body.document
        onRevisionChanged: {
            if (body.document.revision === body.revision)
                return
            body.revision = body.document.revision
            var width = body.document.pageWidth(0)
            if (width === body.pageWidth)
                body.drop()
            else
                body.wrapped(width)
        }
    }

    Paper {
        id: paper

        objectName: "paper"
        anchors.fill: parent
        document: body.document
        zoom: body.zoom
        zooming: body.stretching
        wide: true
        viewX: flick.contentX
        viewY: flick.contentY - header.height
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
        anchors.fill: parent
        interactive: !pinch.active
        flickableDirection: Flickable.VerticalFlick
        onContentYChanged: if (moving) body.scrolled()
        contentWidth: body.stretching ? paper.fullWidth : width
        contentHeight: header.height + paper.fullHeight + motion.reserved

        NotedHeader {
            id: header

            objectName: "header"
            x: flick.contentX
            width: flick.width
            title: body.title
            note: body.document.note
        }
        Item {
            id: space

            y: header.height
            width: flick.width
            height: paper.fullHeight + motion.size

            Touch {
                objectName: "touch"
                anchors.fill: parent
                onTapped: body.tap(py)
                onHeld: body.hold(px, py)
            }
            Repeater {
                model: body.marks

                Rectangle {
                    visible: !body.waiting
                    x: modelData.x * body.zoom
                    y: motion.toView(modelData.y * body.zoom)
                    width: modelData.width * body.zoom
                    height: modelData.height * body.zoom
                    color: Theme.rgba(Theme.highlightBackgroundColor, 0.35)
                }
            }
            Gap {
                objectName: "gap"
                x: flick.contentX
                y: body.shownGapAt
                width: parent.width
                height: motion.size
                visible: height > 0
                copied: body.held && body.held.text ? body.held.text : ""
                onFullHeightChanged: motion.fullSize = fullHeight
                Component.onCompleted: motion.fullSize = fullHeight
            }
            Handle {
                id: startHandle

                objectName: "startHandle"
                space: space
                above: true
                visible: !!body.firstMark
                opacity: body.waiting ? 0 : 1
                x: visible ? body.firstMark.x * body.zoom - width / 2 : 0
                y: visible ? motion.toView(body.firstMark.y * body.zoom) - height : 0
                onGrabbed: body.moveOnly(true)
                onMovedTo: body.to = body.spot(px, py)
            }
            Handle {
                id: endHandle

                objectName: "endHandle"
                space: space
                visible: !!body.lastMark
                opacity: body.waiting ? 0 : 1
                x: visible ? (body.lastMark.x + body.lastMark.width) * body.zoom - width / 2 : 0
                y: visible ? motion.toView(body.lastMark.y * body.zoom) + body.lastMark.height * body.zoom : 0
                onGrabbed: body.moveOnly(false)
                onMovedTo: body.to = body.spot(px, py)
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
        toPaper: function(x, y) { return { x: x / body.zoom, y: motion.toPaper(y - header.height) / body.zoom } }
        toContent: function(spot) { return { x: spot.x * body.zoom, y: header.height + motion.toView(spot.y * body.zoom) } }
        onHeldChanged: if (held) body.document.mark(body.heldMark, 0, held.x, held.y)
        onActiveChanged: {
            if (!active)
                return
            motion.arrive()
            body.stretchedZoom = body.zoom
            body.stretching = true
        }
        onStretched: body.stretchedZoom = to
        onFinished: {
            body.zoomed(body.stretchedZoom)
            if (body.arrived())
                body.rest()
        }
    }

    GapMotion {
        id: motion

        objectName: "motion"
        flick: flick
        zoom: body.zoom
        offset: header.height
        paperHeight: paper.fullHeight
    }
}
