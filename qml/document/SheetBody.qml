// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

Item {
    id: body

    property Document document: Document { }
    property string title
    property real zoom
    property int page: document.firstPage
    property var held
    property var shown: ({ name: "", input: "", text: "" })
    readonly property var area: held ? held.areas[0] : null
    readonly property bool dragging: false

    function position() {
        return { page: page, x: grid.contentX / zoom, y: motion.toPaper(grid.contentY) / zoom }
    }

    function moveTo(sheet, x, y) {
        show(sheet)
        grid.contentX = Math.max(0, Math.min(x * zoom, grid.contentWidth - grid.width))
        grid.contentY = Math.max(0, Math.min(y * zoom, grid.contentHeight - grid.height))
    }

    function tap(px, py) {
        if (!motion.covers(py))
            hold(px, py)
    }

    function hold(px, py) {
        var x = px / zoom
        var y = motion.toPaper(py) / zoom
        var found = document.place(page, x, y, x, y)
        if (!found.name || held && held.name === found.name) {
            drop()
            return
        }
        held = found
        shown = found
        motion.openAt((area.y + area.height) * zoom)
    }

    function drop() {
        motion.close()
        held = undefined
    }

    function show(sheet) {
        motion.reset()
        held = undefined
        page = sheet
        sheets.currentIndex = sheet
        grid.contentX = 0
        grid.contentY = 0
    }

    Column {
        id: head

        width: parent.width

        PageHeader {
            title: body.title
        }
        ComboBox {
            id: sheets

            objectName: "sheets"
            visible: body.document.pageCount > 1
            //% "Sheet"
            label: qsTrId("office-document-sheet")
            currentIndex: body.page
            menu: ContextMenu {
                Repeater {
                    model: body.document.pageCount

                    MenuItem {
                        text: body.document.pageName(index)
                    }
                }
            }
            onCurrentIndexChanged: {
                if (currentIndex >= 0 && currentIndex !== body.page)
                    body.show(currentIndex)
            }
        }
    }

    LineNames {
        id: letters

        objectName: "letters"
        anchors {
            left: numbers.right
            right: parent.right
            top: head.bottom
        }
        height: Theme.itemSizeExtraSmall * 0.6
        zoom: body.zoom
        view: grid.contentX
        current: body.held ? body.held.name.replace(/[0-9]/g, "") : ""
        linesBetween: function(from, to) { return body.document.columns(body.page, from, to) }
    }

    LineNames {
        id: numbers

        objectName: "numbers"
        anchors {
            top: letters.bottom
            bottom: parent.bottom
        }
        width: widest.width + 2 * Theme.paddingMedium
        upright: true
        zoom: body.zoom
        view: grid.contentY
        gapAt: motion.at
        gapSize: motion.size
        current: body.held ? body.held.name.replace(/[A-Z]/g, "") : ""
        linesBetween: function(from, to) { return body.document.rows(body.page, from, to) }

        TextMetrics {
            id: widest

            readonly property real end: body.document.pageHeight(body.page) - 1
            readonly property var last: body.document.rows(body.page, end, end)[0]

            font.pixelSize: Theme.fontSizeExtraSmall
            text: last ? last.name : ""
        }
    }

    Paper {
        id: paper

        anchors.fill: grid
        document: body.document
        page: body.page
        zoom: body.zoom
        viewX: grid.contentX
        viewY: grid.contentY
        gapAt: motion.at
        gapSize: motion.size
    }

    SilicaFlickable {
        id: grid

        readonly property bool atFirstColumn: contentX <= 0
        property real startX
        property real startY
        property real seenY
        property int locked: Flickable.HorizontalAndVerticalFlick

        function lock(x, y) {
            if (!dragging || locked !== Flickable.HorizontalAndVerticalFlick)
                return
            var across = Math.abs(x - startX)
            var down = Math.abs(y - startY)
            if (Math.max(across, down) < Theme.startDragDistance)
                return
            if (across < down * 0.45) {
                locked = Flickable.VerticalFlick
                contentX = startX
            } else if (down < across * 0.45) {
                locked = Flickable.HorizontalFlick
            }
        }

        objectName: "grid"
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
        contentWidth: paper.fullWidth
        contentHeight: paper.fullHeight + motion.reserved
        onContentXChanged: lock(contentX, contentY)
        onContentYChanged: {
            lock(contentX, seenY)
            seenY = contentY
        }
        onDraggingChanged: {
            startX = contentX
            startY = contentY
        }
        onMovementEnded: {
            touch.leftwards = false
            locked = Flickable.HorizontalAndVerticalFlick
        }

        Item {
            width: paper.fullWidth
            height: paper.fullHeight + motion.size

            Touch {
                id: touch

                property bool leftwards

                objectName: "touch"
                anchors.fill: parent
                onPressed: {
                    grid.locked = Flickable.HorizontalAndVerticalFlick
                    leftwards = false
                }
                onPositionChanged: leftwards = mouse.x < pressX
                onTapped: body.tap(px, py)
            }
            Rectangle {
                visible: !!body.area
                x: visible ? body.area.x * body.zoom : 0
                y: visible ? motion.toView(body.area.y * body.zoom) : 0
                width: visible ? body.area.width * body.zoom : 0
                height: visible ? body.area.height * body.zoom : 0
                color: Theme.rgba(Theme.highlightBackgroundColor, 0.35)
            }
            Gap {
                objectName: "gap"
                x: grid.contentX
                y: motion.at
                width: grid.width
                height: motion.size
                visible: height > 0
                place: body.shown.name
                content: body.shown.input
                copied: body.shown.text
                onFullHeightChanged: motion.fullSize = fullHeight
                Component.onCompleted: motion.fullSize = fullHeight
            }
        }
    }

    GapMotion {
        id: motion

        objectName: "motion"
        flick: grid
        paperHeight: paper.fullHeight
    }
}
