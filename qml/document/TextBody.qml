// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

Item {
    id: body

    property Document document: Document { }
    property string title
    property real zoom
    property var from
    property var to
    readonly property real layoutWidth: document.layoutWidth
    readonly property var held: from && to ? document.place(0, from.x, from.y, to.x, to.y) : null
    readonly property var marks: held && held.areas ? held.areas : []
    readonly property var firstMark: marks.length > 0 ? marks[0] : null
    readonly property var lastMark: marks.length > 0 ? marks[marks.length - 1] : null
    readonly property bool dragging: startHandle.pressed || endHandle.pressed

    function spot(px, py) {
        return { x: px / zoom, y: motion.toPaper(py) / zoom }
    }

    function position() {
        var y = motion.toPaper(flick.contentY - header.height) / zoom
        return { page: 0, x: 0, y: Math.max(0, y) }
    }

    function moveTo(page, x, y) {
        motion.reset()
        from = undefined
        to = undefined
        var last = Math.max(0, flick.contentHeight - flick.height)
        flick.contentY = y > 0 ? Math.min(last, header.height + y * zoom) : 0
        keep()
    }

    function keep() {
        document.keep(0, 0, position().y)
    }

    function tap(py) {
        if (!motion.covers(py))
            drop()
    }

    function hold(px, py) {
        if (motion.covers(py))
            return
        var at = spot(px, py)
        if (!document.place(0, at.x, at.y, at.x, at.y).text)
            return
        from = at
        to = at
        openGap()
    }

    function openGap() {
        motion.openAt((lastMark.y + lastMark.height) * zoom + Theme.paddingSmall)
    }

    function drop() {
        motion.close()
        from = undefined
        to = undefined
    }

    function straighten() {
        if (held && held.turned) {
            var first = to
            to = from
            from = first
        }
    }

    onLayoutWidthChanged: keep()
    onDraggingChanged: {
        if (dragging)
            motion.close()
        else if (lastMark)
            openGap()
    }

    Connections {
        target: body.document
        onRevisionChanged: {
            var at = body.document.kept()
            if (at.page === undefined)
                body.drop()
            else
                body.moveTo(at.page, at.x, at.y)
        }
    }

    Paper {
        id: paper

        anchors.fill: parent
        document: body.document
        zoom: body.zoom
        viewY: flick.contentY - header.height
        gapAt: motion.at
        gapSize: motion.size
    }

    SilicaFlickable {
        id: flick

        objectName: "flick"
        anchors.fill: parent
        contentHeight: header.height + paper.fullHeight + motion.reserved

        PageHeader {
            id: header

            objectName: "header"
            title: body.title
        }
        Item {
            id: space

            y: header.height
            width: parent.width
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
                    x: modelData.x * body.zoom
                    y: motion.toView(modelData.y * body.zoom)
                    width: modelData.width * body.zoom
                    height: modelData.height * body.zoom
                    color: Theme.rgba(Theme.highlightBackgroundColor, 0.35)
                }
            }
            Gap {
                objectName: "gap"
                y: motion.at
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
                x: visible ? body.firstMark.x * body.zoom - width / 2 : 0
                y: visible ? motion.toView(body.firstMark.y * body.zoom) - height : 0
                onGrabbed: body.straighten()
                onMovedTo: body.from = body.spot(px, py)
            }
            Handle {
                id: endHandle

                objectName: "endHandle"
                space: space
                visible: !!body.lastMark
                x: visible ? (body.lastMark.x + body.lastMark.width) * body.zoom - width / 2 : 0
                y: visible ? motion.toView(body.lastMark.y * body.zoom) + body.lastMark.height * body.zoom : 0
                onGrabbed: body.straighten()
                onMovedTo: body.to = body.spot(px, py)
            }
        }

        VerticalScrollDecorator { }
    }

    GapMotion {
        id: motion

        objectName: "motion"
        flick: flick
        offset: header.height
        paperHeight: paper.fullHeight
    }
}
