// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

Item {
    id: body

    property bool front: true
    property Document document: Document { }
    property Finder finder: Finder { }
    property string title
    property bool turned
    property real zoom: plainZoom
    property int page: document.firstPage
    property var pageIds: []
    property int revision
    property string mode
    property string cell
    property string original
    property string from
    property string to
    property int blockedBy
    property int lent
    property int question
    property string held
    property bool plain
    property int pointed: -1
    property string pointedCell
    property var typed: ({})
    property var references: []
    property real pull
    property real pullAside
    property bool late
    property bool used
    property bool warned
    property int patience: 600
    property real touchedAt: -1
    readonly property bool typing: mode === "typing"
    readonly property bool selecting: mode === "selecting"
    readonly property bool occupied: mode !== ""
    readonly property bool blocked: blockedBy > 0
    readonly property var block: revision > 0 && selecting ? document.block(page, from, to) : ({})
    readonly property var cellArea: areaOf(typing ? cell : "", revision)
    readonly property string current: typing ? cell : selecting && block.first ? block.first : ""
    readonly property bool handled: startHandle.held || endHandle.held || pointHandle.held
    readonly property bool dragging: handled || pinch.active
    readonly property real plainZoom: Theme.fontSizeMedium / (11 * 96 / 72)
    readonly property real barHeight: Theme.itemSizeSmall
    readonly property real headRoom: header.folded ? 0 : mode === "" ? header.height + (several ? tabs.height : 0) : turned && typing ? 0 : barHeight
    readonly property bool pending: typing && field.editing && field.text !== original
    readonly property bool fixed: revision > 0 && document.isFixed()
    readonly property bool several: document.pageCount > 1

    property real headHeight: headRoom
    property var shown: ({})
    property bool atHit
    property bool searching

    signal searchAsked(string words)

    function areaOf(name, revision) {
        return revision > 0 && name !== "" ? document.block(page, name, name).area : undefined
    }

    function nameAt(px, py) {
        var at = panes.toPaper(px, py)
        var x = at.x / zoom
        var y = (at.y === py ? motion.toPaper(py) : at.y) / zoom
        return document.place(page, x, y, x, y).name || ""
    }

    function touched(px, py) {
        var at = panes.toPaper(px, py)
        return { row: at.y !== py, column: at.x !== px, x: at.x / zoom, below: py >= motion.at + motion.size }
    }

    function keepInPlace(name, touch) {
        var apart = !!touch && !touch.column && panes.holdsColumn(areaOf(name, revision))
        touchedAt = apart ? touch.x : -1
        used = true
        if (!touch)
            return
        if (touch.column)
            grid.contentX = 0
        if (touch.row) {
            motion.arrive()
            grid.contentY = 0
        }
    }

    function inputOf(name) {
        var known = typed[page + "!" + name]
        if (known && known.step > document.lastStep)
            return known.input
        var middle = areaOf(name, revision)
        var x = middle.x + middle.width / 2
        var y = middle.y + middle.height / 2
        return document.place(page, x, y, x, y).input
    }

    function position() {
        return { page: page, x: grid.contentX / zoom, y: motion.toPaper(grid.contentY) / zoom }
    }

    function moveTo(sheet, x, y) {
        show(sheet)
        grid.contentX = Math.max(0, Math.min(x * zoom, grid.contentWidth - grid.width))
        grid.contentY = Math.max(0, Math.min(y * zoom, grid.contentHeight - grid.height))
    }

    function searchFrom() {
        var from = position()
        return { page: from.page, x: from.x + panes.columnsTaken / zoom, y: from.y + panes.rowsTaken / zoom }
    }

    function makeRoom() {
        if (blocked || !commit())
            return false
        if (mode !== "")
            drop()
        return true
    }

    function goToHit() {
        var area = finder.hit.areas[0]
        if (finder.hit.page !== page)
            show(finder.hit.page)
        atHit = true
        grid.contentX = beyond(panes.columnsKept, grid.contentX, grid.width, area.x * zoom, area.width * zoom, grid.contentWidth)
        grid.contentY = beyond(panes.rowsKept, grid.contentY, grid.height, area.y * zoom, area.height * zoom, grid.contentHeight)
    }

    function beyond(kept, from, room, start, size, most) {
        if (start + size <= kept)
            return from
        return Math.max(0, within(from + kept, room - kept, Math.max(kept, start), size, most) - kept)
    }

    function within(from, room, start, size, most) {
        if (start >= from && start + size <= from + room)
            return from
        return Math.max(0, Math.min(start - Math.max(0, room - size) / 3, most - room))
    }

    function tap(px, py) {
        if (motion.covers(py) || blocked)
            return
        Qt.inputMethod.commit()
        var name = nameAt(px, py)
        if (fixed)
            look(name, touched(px, py))
        else if (selecting)
            drop()
        else if (name !== "" && !(typing && (name === cell || pointAt(name))) && commit())
            type(name, touched(px, py))
    }

    function hold(px, py) {
        if (motion.covers(py) || blocked)
            return
        var name = nameAt(px, py)
        if (name !== "" && commit())
            select(name, touched(px, py))
    }

    function look(name, touch) {
        if (!warned) {
            warned = true
            //% "Only xlsx files can be edited"
            Notices.show(qsTrId("office-sheet-other-format"), Notice.Long)
        }
        if (name === "" || name === block.first)
            drop()
        else
            select(name, touch)
    }

    function type(name, touch, seen) {
        if (document.isLocked(page, name)) {
            //% "This cell can't be changed"
            Notices.show(qsTrId("office-sheet-protected"))
            drop()
            return
        }
        keepInPlace(name, touch)
        mode = "typing"
        plain = document.keepsText(page, name)
        tools.wanted = false
        cell = name
        original = inputOf(name)
        lent = 0
        pointed = -1
        pointedCell = ""
        field.problem = ""
        field.begin(original, true)
        read()
        motion.follow((cellArea.y + cellArea.height) * zoom, seen, !!touch && touch.below)
        showCell()
    }

    function read() {
        var formula = !plain && field.text.charAt(0) === "="
        references = plain ? [] : Formula.references(field.text)
        question = formula ? document.askResult(page, cell, field.text) : 0
        if (!formula)
            field.result = ""
    }

    function pointAt(name) {
        var made = plain ? {} : Formula.point(field.text, field.caret, pointed, name)
        if (made.text === undefined)
            return false
        pointed = made.start
        if (name.indexOf(":") < 0)
            pointedCell = name
        field.put(made.text, made.caret)
        return true
    }

    function mistake() {
        return plain ? "" : Formula.problem(field.text)
    }

    function offer() {
        if (!typing || !field.editing)
            return true
        Qt.inputMethod.commit()
        var problem = field.text === original ? "" : mistake()
        if (problem !== "")
            field.problem = explain(problem)
        return problem === ""
    }

    function commit() {
        if (!offer())
            return false
        if (!typing || !field.editing || !lent && !pending)
            return true
        lent = 0
        var step = document.changeCell(page, cell, field.text)
        typed[page + "!" + cell] = { step: step, input: field.text }
        original = field.text
        return true
    }

    function lend() {
        Qt.inputMethod.commit()
        if (!pending || mistake() !== "")
            return
        lent = document.lendCell(page, cell, field.text)
        original = field.text
    }

    function lendOut() {
        if (!offer())
            return false
        lend()
        return true
    }

    function cancel() {
        drop()
        if (!lent)
            return
        lent = 0
        wait(document.takeBack())
    }

    function refuse(step) {
        if (step !== lent)
            return
        lent = 0
        original = inputOf(cell)
    }

    function explain(problem) {
        //% "Check the values: %1"
        return /^[A-Z0-9.]+\(/.test(problem) ? qsTrId("office-formula-values").arg(problem)
                                             //% "There is a mistake in this formula"
                                             : qsTrId("office-formula-mistake")
    }

    function accept() {
        if (!commit())
            return
        var next = document.beside(page, cell, 1, 0)
        if (next === "")
            drop()
        else
            type(next, undefined, cellArea.y * zoom)
    }

    function select(name, touch) {
        field.finish()
        keepInPlace(name, touch)
        mode = "selecting"
        held = name
        from = name
        to = name
        tools.reset()
        tools.wanted = true
        add()
        openTools()
    }

    function add() {
        summary.sum = block.name ? document.sum(page, block.name) : ""
    }

    function openTools() {
        if (!block.area || dragging)
            return
        var bottom = (block.area.y + block.area.height) * zoom
        var last = grid.contentY + motion.room - tools.fullHeight - Theme.itemSizeSmall
        if (bottom > last && block.area.height * zoom > motion.room - tools.fullHeight) {
            var row = document.rows(page, last / zoom, last / zoom)[0]
            bottom = Math.max(block.area.y, row.start) * zoom
        }
        motion.openAt(bottom)
    }

    function drop() {
        field.finish()
        field.letters = false
        mode = ""
        motion.close()
    }

    function wake() {
        if (typing)
            field.resume()
    }

    function show(sheet) {
        if (commit() && sheet !== page)
            open(sheet)
    }

    function open(sheet) {
        field.finish()
        mode = ""
        motion.reset()
        atHit = false
        page = sheet
        grid.contentX = 0
        grid.contentY = 0
    }

    function sheetNames() {
        var names = []
        for (var sheet = 0; sheet < document.pageCount; ++sheet)
            names.push(document.pageName(sheet))
        return names
    }

    function showNew() {
        follow()
        revision = document.revision
    }

    function follow() {
        var before = pageIds
        var shown = before[page]
        var now = []
        for (var sheet = 0; sheet < document.pageCount; ++sheet)
            now.push(document.pageId(sheet))
        pageIds = now
        if (now.length === 0 || now.join() === before.join())
            return
        var added = now.filter(function(id) { return before.indexOf(id) < 0 })
        if (before.length === 0)
            open(document.firstPage)
        else if (added.length > 0)
            open(now.indexOf(added[0]))
        else if (now.indexOf(shown) >= 0)
            page = now.indexOf(shown)
        else
            open(Math.min(page, now.length - 1))
    }

    function changeSheets(sheet, tool, value) {
        wait(document.changeSheets(sheet, tool, value))
    }

    function listSheets() {
        if (!commit())
            return
        drop()
        var list = pageStack.push(Qt.resolvedUrl("SheetsPage.qml"), { document: document, current: page })
        list.picked.connect(show)
        list.changed.connect(changeSheets)
    }

    function wait(step) {
        blockedBy = step
        drop()
    }

    function use(name, value) {
        if (blocked)
            return
        if (name === "freezePanes" && !panes.fits(areaOf(value, revision))) {
            //% "The rows and columns to freeze don't fit on the screen"
            Notices.show(qsTrId("office-sheet-freeze-too-large"), Notice.Long)
            return
        }
        var step = name === "paste" ? document.changeArea(page, block.name, ownCopy.isNewest() ? "pasteOwn" : name, Clipboard.text)
                                    : document.changeArea(page, block.name, name, value)
        if (name === "copy" || name === "cut")
            ownCopy.ask(step)
        if (/^(paste|insert|delete|sort)/.test(name))
            wait(step)
        else if (/freeze/i.test(name))
            drop()
        if (name === "freezePanes") {
            grid.contentX = 0
            motion.run(0, 0)
        }
    }

    function openMore() {
        var start = document.block(page, block.name, held).name === block.name ? held : block.first
        var more = pageStack.push(Qt.resolvedUrl("SheetMorePage.qml"), {
            bold: block.bold, rows: block.rows, column: start.replace(/[0-9]/g, ""), cell: start, frozen: panes.there
        })
        more.picked.connect(tools.pick)
    }

    function showCell() {
        var line = touchedAt < 0 ? undefined : document.columns(page, touchedAt, touchedAt)[0]
        showColumn(line ? { x: line.start, width: line.size } : cellArea)
    }

    function showColumn(area) {
        var left = area.x * zoom
        var right = left + area.width * zoom
        if (left < grid.contentX || right - left > grid.width)
            grid.contentX = Math.floor(left)
        else if (right > grid.contentX + grid.width)
            grid.contentX = Math.ceil(right - grid.width)
    }

    function sideOf(block, atEnd) {
        var area = block.area
        var cell = area ? areaOf(atEnd ? block.last : block.first, revision) : undefined
        return cell ? Qt.rect(area.x + (atEnd ? area.width : 0), cell.y, 0, cell.height) : undefined
    }

    function pointedBlock(references, revision) {
        var here = references.filter(function(part) { return part.start === pointed })[0]
        return typing && pointedCell !== "" && here && revision > 0 ? document.block(page, here.name, here.name) : ({})
    }

    function insetIn(area) {
        return area ? Math.min(Theme.paddingMedium, area.width * zoom / 2) : 0
    }

    function heldText(first, last, revision) {
        return first !== "" && revision > 0 && document.block(page, first, first).last === last ? inputOf(first) : ""
    }

    function grab(end) {
        var first = block.first
        var last = block.last
        from = end ? first : last
        to = end ? last : first
    }

    function pullAt(place, size) {
        var zone = Theme.itemSizeSmall / 2
        var past = Math.max(0, place - size + zone) - Math.max(0, zone - place)
        return Math.max(-1, Math.min(1, past / zone))
    }

    function stretchTo(px, py) {
        var name = nameAt(Math.max(0, px), Math.max(0, py))
        if (name === "")
            return
        if (pointHandle.held)
            pointAt(document.block(page, pointedCell, name).name)
        else
            to = name
    }

    Behavior on headHeight {
        enabled: body.used

        NumberAnimation { duration: 200; easing.type: Easing.InOutQuad }
    }

    onBlockChanged: if (block.name) shown = block
    Component.onCompleted: showNew()
    onRevisionChanged: if (selecting && !handled) add()
    onHandledChanged: {
        pull = 0
        pullAside = 0
        if (!selecting)
            return
        if (handled) {
            motion.close()
        } else {
            add()
            released.start()
        }
    }

    Timer {
        interval: body.patience
        running: body.document.working
        onTriggered: body.late = true
    }
    Timer {
        id: released

        interval: 1
        onTriggered: if (body.selecting) body.openTools()
    }
    Timer {
        function further(place, way, last) {
            return Math.max(0, Math.min(last, place + way * Theme.paddingMedium))
        }

        interval: 16
        repeat: true
        running: (body.pull !== 0 || body.pullAside !== 0) && body.handled
        onTriggered: {
            var x = grid.contentX
            var y = grid.contentY
            grid.contentX = further(x, body.pullAside, grid.contentWidth - grid.width)
            grid.contentY = further(y, body.pull, grid.contentHeight - grid.height)
            var by = Qt.point(grid.contentX - x, grid.contentY - y)
            if (by.x !== 0 || by.y !== 0)
                grid.stretch(Qt.point(grid.reach.x + by.x, grid.reach.y + by.y), Qt.point(grid.finger.x + by.x, grid.finger.y + by.y))
        }
    }

    Connections {
        target: body.finder
        onChosen: body.goToHit()
    }
    Connections {
        target: body.document
        onRevisionChanged: body.showNew()
        onWorkingChanged: body.late = false
        onTold: {
            if (question === body.question)
                field.result = answer
        }
        onCellsCopied: ownCopy.take(step, text)
        onAnswered: {
            if (step >= body.blockedBy)
                body.blockedBy = 0
            if (problem !== "") {
                tools.reset()
                ownCopy.refuse(step)
                body.refuse(step)
                //% "This change is not possible here"
                Notices.show(qsTrId("office-sheet-refused"))
            }
        }
    }

    OwnCopy {
        id: ownCopy

        objectName: "ownCopy"
    }

    SilicaFlickable {
        objectName: "pulley"
        anchors.fill: parent
        interactive: !pinch.active && !pad.touched
        contentWidth: width
        contentHeight: height

        SaveMenu {
            document: body.document
            pending: body.pending
            ready: body.commit
            onSearch: body.searchAsked("")
            //% "Sheets"
            other: body.fixed ? "" : qsTrId("office-sheets-title")
            otherEnabled: !body.blocked
            onOtherChosen: body.listSheets()
        }
        Column {
            id: head

            objectName: "head"
            width: parent.width
            opacity: body.mode === "" ? 1 : 0
            visible: opacity > 0 && !header.folded

            Behavior on opacity { FadeAnimation {} }

            NotedHeader {
                id: header

                objectName: "header"
                leftMargin: strip.shown ? strip.x + strip.width : Theme.horizontalPageMargin
                title: body.title
                note: body.document.note
                sideBySide: body.turned && !strip.shown
                yields: body.searching && body.mode === ""
                space: body.height - (body.several ? tabs.height : 0) - letters.height
            }
            SheetTabs {
                id: tabs

                objectName: "tabs"
                visible: body.several
                width: parent.width
                enabled: !body.blocked
                names: body.revision > 0 ? body.sheetNames() : []
                page: body.page
                onChosen: body.show(sheet)
            }
        }
        Item {
            id: bar

            objectName: "bar"
            width: parent.width
            height: body.barHeight
            opacity: body.mode !== "" && body.headRoom > 0 ? 1 : 0
            visible: opacity > 0

            Behavior on opacity { FadeAnimation {} }

            Label {
                anchors {
                    left: parent.left
                    leftMargin: strip.x + strip.width + Theme.paddingLarge
                    right: parent.right
                    rightMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                horizontalAlignment: Text.AlignRight
                truncationMode: TruncationMode.Fade
                color: Theme.highlightColor
                text: body.title
            }
        }
        BusyIndicator {
            readonly property bool cornered: body.headRoom === 0

            objectName: "busy"
            x: ((cornered ? numbers.width : strip.x) - width) / 2
            y: cornered ? letters.y + (letters.height - height) / 2 : strip.y + (strip.height - height) / 2
            size: BusyIndicatorSize.ExtraSmall
            running: body.late
        }
        EditStrip {
            id: strip

            objectName: "strip"
            x: Theme.itemSizeSmall
            y: body.mode === "" ? header.topMargin + (header.titleHeight - height) / 2 : (bar.height - height) / 2
            visible: shown && body.headRoom > 0
            document: body.document
            blocked: body.blocked
            pending: body.pending
            ready: body.commit
            onUsed: body.wait(step)
        }

        LineNames {
            id: letters

            objectName: "letters"
            anchors {
                left: numbers.right
                leftMargin: panes.columnsTaken
                right: grid.right
            }
            y: body.headHeight
            height: Theme.itemSizeExtraSmall * 0.6
            zoom: body.zoom
            leastZoom: pinch.least
            unsettled: pinch.stepping
            view: grid.contentX + panes.columnsTaken
            current: body.current.replace(/[0-9]/g, "")
            linesBetween: function(from, to) { return body.revision > 0 ? body.document.columns(body.page, from, to) : [] }
        }

        LineNames {
            id: numbers

            objectName: "numbers"
            anchors {
                top: letters.bottom
                topMargin: panes.rowsTaken
                bottom: grid.bottom
            }
            width: widest.width + 2 * Theme.paddingMedium
            upright: true
            zoom: body.zoom
            leastZoom: pinch.least
            unsettled: pinch.stepping
            view: grid.contentY + panes.rowsTaken
            cut: motion.cut
            gapSize: motion.size
            current: body.current.replace(/[A-Z]/g, "")
            linesBetween: function(from, to) { return body.revision > 0 ? body.document.rows(body.page, from, to) : [] }

            TextMetrics {
                id: widest

                readonly property var last: {
                    var end = body.revision > 0 ? body.document.pageHeight(body.page) - 1 : -1
                    return end > 0 ? body.document.rows(body.page, end, end)[0] : undefined
                }

                font.pixelSize: Theme.fontSizeExtraSmall
                text: last ? last.name : ""
            }
        }

        Paper {
            id: paper

            anchors {
                fill: grid
                leftMargin: panes.columnsSolid
                topMargin: panes.rowsSolid
            }
            document: body.document
            revision: body.revision
            page: body.page
            zoom: body.zoom
            zooming: pinch.active
            viewX: grid.contentX + panes.columnsSolid
            viewY: grid.contentY + panes.rowsSolid
            gapAt: motion.at
            gapSize: motion.size
        }

        FrozenPanes {
            id: panes

            objectName: "panes"
            anchors.fill: grid
            paper: paper
            flick: grid
            letters: letters
            numbers: numbers
            wanted: body.mode === ""
            stirred: (touch.pressed || grid.dragging) && !pinch.active
            leastZoom: pinch.least
            roomAcross: body.width - numbers.width
            roomDown: header.space - header.height + (header.folded && body.several ? tabs.height : 0)
        }

        SheetMarks {
            objectName: "searchMarks"
            anchors.fill: grid
            finder: body.finder
            panes: panes
            paper: paper
            flick: grid
            motion: motion
            page: body.page
            zoom: body.zoom
        }
        WideFlick {
            id: grid

            property point reach
            property point finger
            readonly property real seenWidth: width
            readonly property real seenHeight: height

            function stretch(to, by) {
                reach = to
                finger = by
                body.pull = body.pullAt(by.y - contentY, height)
                body.pullAside = body.pullAt(by.x - contentX, width)
                body.stretchTo(to.x, to.y)
            }

            objectName: "grid"
            anchors {
                left: numbers.right
                right: parent.right
                top: letters.bottom
                bottom: body.selecting ? summary.top : desk.top
            }
            interactive: !pinch.active
            contentWidth: paper.fullWidth
            contentHeight: paper.fullHeight + motion.reserved
            onMovementStarted: body.atHit = false
            onSeenHeightChanged: {
                motion.keepInSight()
                if (body.atHit && !body.occupied && body.finder.fresh && body.finder.count > 0)
                    body.goToHit()
            }
            onSeenWidthChanged: {
                if (!body.typing || !body.cellArea)
                    return
                body.showCell()
                contentY = Math.min(contentY, body.cellArea.y * body.zoom)
            }

            Item {
                id: space

                width: paper.fullWidth
                height: paper.fullHeight + motion.size

                Touch {
                    id: touch

                    objectName: "touch"
                    anchors.fill: parent
                    onTapped: body.tap(px, py)
                    onHeld: body.hold(px, py)
                }
                HeldCells {
                    objectName: "selection"
                    area: body.selecting ? body.block.area : undefined
                    zoom: body.zoom
                    toView: motion.toView
                    cut: motion.cut
                }
                Repeater {
                    model: body.typing ? body.references.slice(0, 60) : []

                    CellFrame {
                        readonly property bool here: modelData.sheet === "" || body.revision > 0 && modelData.sheet === body.document.pageName(body.page)

                        objectName: "reference"
                        area: here && body.revision > 0
                              ? body.document.block(body.page, modelData.name, modelData.name).area : undefined
                        zoom: body.zoom
                        toView: motion.toView
                        border.color: field.paperHues[modelData.number % field.paperHues.length]
                    }
                }
                CellFrame {
                    objectName: "typed"
                    area: body.cellArea
                    zoom: body.zoom
                    toView: motion.toView
                    color: field.text === body.original ? "transparent" : "white"
                    border.color: Theme.highlightDimmerColor
                    clip: true

                    Text {
                        anchors {
                            fill: parent
                            margins: 2 * parent.border.width
                        }
                        visible: field.text !== body.original
                        horizontalAlignment: implicitWidth > width ? Text.AlignRight : Text.AlignLeft
                        verticalAlignment: Text.AlignBottom
                        font.pixelSize: Math.max(1, Math.round(body.zoom * 11 * 96 / 72))
                        textFormat: Text.PlainText
                        color: "black"
                        text: field.text
                    }
                }
                Gap {
                    id: gap

                    objectName: "gap"
                    z: 1
                    x: grid.contentX
                    y: motion.at
                    width: grid.width
                    height: motion.size
                    visible: height > 0
                    place: body.fixed ? tools.place : ""
                    content: body.fixed ? body.heldText(tools.first, tools.last, body.revision) : ""

                    SheetTools {
                        id: tools

                        property bool wanted

                        objectName: "tools"
                        width: parent.width
                        wide: body.turned
                        height: visible ? fullHeight : 0
                        visible: wanted
                        first: body.shown.first || ""
                        last: body.shown.last || ""
                        number: body.shown.number || "General"
                        filled: true
                        fixed: body.fixed
                        pasting: Clipboard.hasText
                        columnWidth: body.shown.columnWidth || 0
                        onTool: body.use(name, value)
                        onMore: body.openMore()
                    }
                }
                Handle {
                    id: startHandle

                    objectName: "startHandle"
                    above: true
                    visible: body.selecting && !!area
                    space: space
                    motion: motion
                    zoom: body.zoom
                    inset: body.insetIn(body.block.area)
                    area: body.sideOf(body.block, false)
                    other: endHandle.area
                    onTaken: body.grab(false)
                    onMissed: body.tap(px, py)
                    onMovedTo: grid.stretch(Qt.point(px, py), finger)
                }
                Handle {
                    id: endHandle

                    objectName: "endHandle"
                    visible: startHandle.visible
                    space: space
                    motion: motion
                    zoom: body.zoom
                    inset: body.insetIn(body.block.area)
                    area: body.sideOf(body.block, true)
                    other: startHandle.area
                    onTaken: body.grab(true)
                    onMissed: body.tap(px, py)
                    onMovedTo: grid.stretch(Qt.point(px, py), finger)
                }
                Handle {
                    id: pointHandle

                    readonly property var pointed: body.pointedBlock(body.references, body.revision)

                    objectName: "pointHandle"
                    visible: !!area
                    space: space
                    motion: motion
                    zoom: body.zoom
                    inset: body.insetIn(pointed.area)
                    area: body.sideOf(pointed, true)
                    onMissed: body.tap(px, py)
                    onMovedTo: grid.stretch(Qt.point(px, py), finger)
                }
            }
        }

        Spotlight {
            objectName: "spotlight"
            shown: body.front && tools.visible && motion.open && motion.inSight()
            flick: grid
            menu: gap
            areas: {
                var area = body.selecting ? body.block.area : undefined
                if (!area)
                    return []
                var top = motion.toView(area.y * body.zoom)
                var bottom = motion.toView((area.y + area.height) * body.zoom - 1) + 1
                return [Qt.rect(area.x * body.zoom, top, area.width * body.zoom, bottom - top)]
            }
        }
        SheetSummary {
            id: summary

            objectName: "summary"
            anchors.bottom: parent.bottom
            visible: body.selecting
            cells: body.shown.cells || 0
        }
        Rectangle {
            id: desk

            property real shown: body.typing ? 1 : 0
            readonly property real fullHeight: field.implicitHeight

            objectName: "desk"
            anchors.bottom: pad.top
            width: parent.width
            height: fullHeight * shown
            visible: height > 0
            clip: shown < 1
            color: pad.ground

            Behavior on shown { NumberAnimation { duration: 200; easing.type: Easing.InOutQuad } }

            MouseArea { anchors.fill: parent }
            FormulaField {
                id: field

                objectName: "field"
                width: parent.width
                place: body.cell
                decimal: pad.decimal
                references: body.references
                onEdited: {
                    problem = ""
                    body.read()
                }
                onAccepted: body.accept()
                onCancelled: body.cancel()
                onKeyboardGone: field.letters = false
            }
        }
        NumberPad {
            id: pad

            objectName: "pad"
            open: body.typing && !field.letters && pageStack.panelSize === 0
            turned: body.turned
            roomWidth: body.width
            roomHeight: body.height
            decimal: body.revision > 0 ? body.document.decimalMark() : "."
            onKey: field.press(text)
            onWord: field.word(name)
            onLetters: field.letters = true
            onMore: {
                field.keep()
                var list = pageStack.push(Qt.resolvedUrl("FunctionPage.qml"), { functions: Formula.functions() })
                list.picked.connect(field.word)
            }
        }

        PinchZoom {
            id: pinch

            objectName: "pinch"
            anchors {
                left: parent.left
                right: grid.right
                top: letters.top
                bottom: grid.bottom
            }
            flick: grid
            zoom: body.zoom
            least: body.plainZoom * 0.4
            most: body.plainZoom * 3
            toPaper: function(x, y) { return { x: x / body.zoom, y: motion.toPaper(y) / body.zoom } }
            toContent: function(spot) { return { x: spot.x * body.zoom, y: motion.toView(spot.y * body.zoom) } }
            onActiveChanged: {
                motion.arrive()
                if (!active && body.selecting && !motion.open)
                    released.start()
            }
            onStretched: body.zoom = to
        }
    }

    GapMotion {
        id: motion

        objectName: "motion"
        flick: grid
        zoom: body.zoom
        paperHeight: paper.fullHeight
        fullSize: body.typing ? 0 : gap.fullHeight
        lift: body.headRoom - body.headHeight
        room: body.height - body.headRoom - letters.height
                    - (body.selecting ? summary.height : body.typing ? desk.fullHeight + (pad.open ? pad.fullSize : 0) : 0)
    }
}
