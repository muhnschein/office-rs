// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

Item {
    id: body

    property Document document: Document { }
    property Finder finder: Finder { }
    property int noted: -1
    property string title
    property bool front: true
    property bool turned
    property real enlarged: 1
    readonly property real fit: width / Math.max(1, document.revision > 0 ? document.pageWidth(0) : 0)
    readonly property real zoom: fit * enlarged
    readonly property bool pulling: startHandle.held || endHandle.held || caretHandle.held || caretHandle.kept || touch.holding
    readonly property bool dragging: pulling || pinch.active
    readonly property int count: document.pageCount
    readonly property real slideWidth: size(zoom).x
    readonly property real slideHeight: size(zoom).y
    readonly property real labelHeight: Theme.itemSizeExtraSmall
    readonly property real step: slideHeight + labelHeight
    readonly property real near: Theme.itemSizeHuge
    readonly property real leastZoom: Math.min(fit, Screen.width * fit / Math.max(1, width))
    readonly property int atOnce: Math.ceil((tallest + 2 * near) / (size(leastZoom).y + labelHeight)) + 1
    readonly property int first: Math.max(0, Math.min(count - atOnce, at(flick.contentY - near)))

    property real tallest: Screen.height
    property int shownLast: -1
    property real placedAt
    property var place: ({ x: 0, y: 0, slide: 0 })

    readonly property var on: document.slide || ({})
    readonly property int held: on.held ? on.page : -1
    readonly property bool occupied: held >= 0
    readonly property bool inText: held >= 0 && !!on.frame
    readonly property bool selecting: inText && document.selecting
    readonly property real room: Math.max(flick.height, (width > Screen.width ? Screen.width : Screen.height) - header.height)
    readonly property bool toolsFit: step + motion.fullSize + Theme.paddingLarge <= room
    readonly property real toolsAt: toolsFit ? motion.at
                                                : Math.max(gapSlide * step, Math.min(motion.at, flick.contentY + room - motion.size))
    readonly property int gapSlide: Math.round(motion.cut) - 1
    readonly property bool cutOff: !toolsFit && motion.size > 0 && !gap.holdsNotes
    readonly property real cutAt: cutOff ? Math.max(0, toolsAt - gapSlide * step) : step
    readonly property alias writing: keys.focus
    property int startsAfter: -1
    property bool seeking
    property bool typesSoon
    property bool resting
    property bool warned
    property var fixedEnd
    property bool arriving
    property var appWindow: typeof __silica_applicationwindow_instance === "undefined" ? null : __silica_applicationwindow_instance
    readonly property var movingEnd: fixedEnd && isSame(document.start, fixedEnd) ? document.end : document.start
    property bool atHit
    property bool searching

    signal searchAsked(string words)

    onEnlargedChanged: shownLast = -1
    onWidthChanged: {
        motion.arrive()
        afterTurn.restart()
    }
    onHeightChanged: {
        tallest = Math.max(tallest, height)
        afterTurn.restart()
    }

    function position() {
        var slide = at(flick.contentY)
        var above = motion.toPaper(flick.contentY) - slide * step
        var shown = step - above
        var next = slide + 1 < count && above > step / 2 && Math.min(step, flick.height - shown) >= shown
        return { page: next ? slide + 1 : slide, x: 0, y: (next ? above - step : above) / zoom }
    }

    function moveTo(slide, x, y) {
        flick.contentY = Math.max(0, Math.min(top(slide) + y * zoom, flick.contentHeight - flick.height))
    }

    function size(zoom) {
        var open = document.revision > 0
        return {
            x: open ? Math.ceil(document.pageWidth(0) * zoom) : 0,
            y: open ? Math.ceil(document.pageHeight(0) * zoom) : 0
        }
    }

    function at(y) {
        return Math.max(0, Math.min(count - 1, Math.floor(motion.toPaper(y) / step + 1e-6)))
    }

    function remember() {
        if (placedAt === fit)
            place = pinch.toPaper(flick.contentX, flick.contentY)
    }

    function putBack() {
        if (placedAt === fit)
            return
        var spot = pinch.toContent(place)
        flick.contentX = Math.max(0, Math.min(spot.x, size(zoom).x - flick.width))
        flick.contentY = Math.max(0, Math.min(spot.y, flick.contentHeight - flick.height))
        placedAt = fit
        remember()
        if (shownLast >= 0)
            reveal(shownLast)
    }

    function revealHeld() {
        if (held < 0 || !motion.open || motion.moving || writing)
            return
        var from = held * step
        if (toolsFit) {
            flick.contentY = seen(flick.contentY, room, from, motion.at + motion.size, flick.contentHeight)
            return
        }
        var word = selecting ? document.start : document.caret
        var top = inText ? Math.max(from, from + word.y * zoom - Theme.itemSizeSmall) : from
        flick.contentY = seen(flick.contentY, room - motion.size, top, wordBottom() + Theme.itemSizeSmall, flick.contentHeight)
    }

    function top(slide) {
        return slide * step + (slide >= Math.round(motion.cut) ? motion.size : 0)
    }

    function searchFrom() {
        return position()
    }

    function makeRoom() {
        hint.putAway()
        if (held >= 0)
            leave()
        return true
    }

    function goToHit() {
        var hit = finder.hit
        shownLast = -1
        atHit = true
        if (hit.inNote) {
            openNotes(hit.page)
            return
        }
        closeNotes()
        var area = hit.areas[0]
        var start = step <= flick.height ? 0 : area.y * zoom
        var size = step <= flick.height ? step : area.height * zoom
        flick.contentY = within(flick.contentY, flick.height, top(hit.page) + start, size, flick.contentHeight)
        flick.contentX = within(flick.contentX, flick.width, area.x * zoom, area.width * zoom, flick.contentWidth)
    }

    function openNotes(slide) {
        notes.paragraphs = finder.noteTexts()
        if (noted === slide && motion.open) {
            bringNote()
            return
        }
        motion.reset()
        gap.holdsNotes = true
        noted = slide
        var end = (slide + 1) * step
        var size = step <= flick.height ? step : labelHeight
        flick.contentY = within(flick.contentY, flick.height, end - size, size, flick.contentHeight)
        motion.openAt(end)
    }

    function closeNotes() {
        if (noted < 0)
            return
        noted = -1
        motion.reset()
    }

    function keepNotes() {
        if (noted < 0)
            return
        if (finder.count > 0 && finder.hit.inNote && finder.hit.page === noted)
            notes.paragraphs = finder.noteTexts()
        else
            closeNotes()
    }

    function clearGap() {
        if (motion.size === 0 && noted < 0)
            gap.holdsNotes = false
    }

    function bringNote() {
        if (noted < 0 || !atHit || !motion.open || motion.moving)
            return
        var line = motion.at + notes.placeOf(finder.hit.paragraph, finder.hit.share)
        var around = Math.max(0, Math.min(Theme.itemSizeExtraSmall, (flick.height - Theme.itemSizeExtraSmall) / 2))
        flick.contentY = within(flick.contentY, flick.height, line - around, Theme.itemSizeExtraSmall + 2 * around, flick.contentHeight)
    }

    function within(from, room, start, size, most) {
        if (start >= from && start + size <= from + room)
            return from
        return Math.max(0, Math.min(start - Math.max(0, room - size) / 3, most - room))
    }

    function show(slide) {
        var page = pageStack.push(Qt.resolvedUrl("../pages/SlidePage.qml"), { document: document, from: slide })
        shownLast = slide
        page.currentChanged.connect(function() {
            atHit = false
            shownLast = page.current
            reveal(shownLast)
        })
    }

    function reveal(slide) {
        var place = Math.max(top(slide) + slideHeight - flick.height, flick.contentY)
        place = Math.min(place, top(slide), flick.contentHeight - flick.height)
        flick.contentY = Math.max(0, place)
    }

    function spot(px, py) {
        return { x: px / zoom, y: py / zoom }
    }

    function spotOn(slide, px, py) {
        return spot(px, motion.toPaper(py) - slide * step)
    }

    function coveredAt(y) {
        return motion.covers(y) || !gap.holdsNotes && motion.size > 0 && y >= toolsAt && y < toolsAt + motion.size
    }

    function wordBottom() {
        return held * step + (inText ? (document.end.y + document.end.height) * zoom : 0)
    }

    function tap(px, py) {
        if (coveredAt(py))
            return
        var slide = at(py)
        if (held < 0) {
            hint.learned()
            show(slide)
            return
        }
        if (!writing || slide !== held) {
            leave()
            return
        }
        write(spotOn(slide, px, py))
    }

    function write(at) {
        Qt.inputMethod.commit()
        document.tap(at.x, at.y)
        type()
    }

    function type() {
        startsAfter = -1
        warned = false
        motion.close()
        typesSoon = !front
        if (typesSoon)
            return
        keys.forceActiveFocus()
        Qt.inputMethod.show()
    }

    function typeHere() {
        document.changeSlide("type", "")
        type()
    }

    function toggleTools() {
        if (writing)
            rest()
        else
            type()
        refold()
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

    function refuse(problem) {
        if (problem !== "other format")
            return
        keys.focus = false
        Qt.inputMethod.hide()
        if (warned)
            return
        warned = true
        //% "Only pptx files can be edited"
        Notices.show(qsTrId("office-slides-other-format"), Notice.Long)
    }

    function leave() {
        rest()
        document.changeSlide("leave", "")
    }

    function hold(px, py) {
        if (coveredAt(py))
            return false
        var slide = at(py)
        var word = spotOn(slide, px, py)
        hint.learned()
        warned = false
        rest()
        shownLast = -1
        noted = -1
        motion.close(py > motion.at)
        document.touchedPage = slide
        arriving = true
        document.holdWord(word.x, word.y)
        return true
    }

    function stretch(px, py) {
        var to = spotOn(document.touchedPage, px, py)
        document.stretch(to.x, to.y)
    }

    function grab(end) {
        rest()
        fixedEnd = end ? document.start : document.end
        document.grab(end)
    }

    function drag(px, py) {
        var to = spot(px, py)
        document.drag(to.x, to.y)
    }

    function isSame(one, other) {
        return one.x === other.x && one.y === other.y
    }

    function showMarkers() {
        if (!arriving || document.moving)
            return
        arriving = false
        if (!selecting)
            return
        startHandle.appear()
        endHandle.appear()
    }

    function refold() {
        if (dragging)
            return
        if (noted >= 0)
            return
        if (held < 0 || writing || typesSoon)
            motion.close()
        else if (motion.open)
            motion.moveTo((held + 1) * step)
        else {
            clearGap()
            motion.openAt((held + 1) * step)
        }
    }

    function follow() {
        keys.refresh()
        showMarkers()
        if (document.moving)
            return
        if (held >= 0)
            document.touchedPage = held
        if (startsAfter >= 0 && count > startsAfter && inText)
            type()
        startsAfter = -1
        if (writing && !inText)
            leave()
        refold()
        if (seeking && !writing && on.page !== undefined)
            reveal(on.page)
        seeking = false
        revealCaret()
    }

    function revealCaret() {
        if (!writing || !inText || dragging || motion.moving || document.moving)
            return
        var box = selecting ? document.end : document.caret
        var y = top(held) + box.y * zoom
        flick.contentY = seen(flick.contentY, flick.height, y - Theme.paddingMedium, y + box.height * zoom + Theme.itemSizeSmall,
                              flick.contentHeight)
        var x = box.x * zoom
        flick.contentX = seen(flick.contentX, flick.width, x - Theme.horizontalPageMargin, x + Theme.horizontalPageMargin,
                              flick.contentWidth)
    }

    function nameOf(kind) {
        switch (kind) {
        case "title":
            //% "Title"
            return qsTrId("office-slide-blank-title")
        case "subtitle":
            //% "Subtitle"
            return qsTrId("office-slide-blank-subtitle")
        default:
            //% "Text"
            return qsTrId("office-slide-blank-text")
        }
    }

    function seen(from, room, first, last, most) {
        return Math.max(0, Math.min(first, Math.max(from, last - room), most - room))
    }

    Ink {
        id: ink

        text: body.document.look ? body.document.look.color || "" : ""
    }

    onPullingChanged: {
        if (pulling) {
            motion.close()
            return
        }
        fixedEnd = undefined
        document.letGo()
    }
    onWritingChanged: if (!resting) refold()
    onFrontChanged: if (front && typesSoon) focusSettled.restart()

    Connections {
        target: body.document
        onStepped: body.follow()
        onAnswered: body.refuse(problem)
        onLostWord: Qt.inputMethod.reset()
    }
    Connections {
        target: body.finder
        onChosen: body.goToHit()
        onChanged: {
            if (body.finder.active && body.finder.fresh)
                body.keepNotes()
        }
        onActiveChanged: {
            if (body.finder.active || body.noted < 0)
                return
            body.noted = -1
            motion.close()
        }
    }

    SilicaFlickable {
        objectName: "pulley"
        anchors.fill: parent
        interactive: !pinch.active
        contentWidth: width
        contentHeight: height

        SaveMenu {
            document: body.document
            onSearch: body.searchAsked("")
        }
        NotedHeader {
            id: header

            objectName: "header"
            leftMargin: strip.shown ? strip.x + strip.width : Theme.horizontalPageMargin
            title: body.title
            //% "%n slides"
            description: qsTrId("office-document-slides", body.document.pageCount)
            note: body.document.note
            sideBySide: body.turned && !strip.shown
            yields: body.searching
            space: body.height
        }
        EditStrip {
            id: strip

            objectName: "strip"
            x: Theme.itemSizeSmall
            y: header.topMargin + (header.titleHeight - height) / 2
            visible: shown && !header.folded
            document: body.document
            onUsed: body.seeking = true
        }
        WideFlick {
            id: flick

            objectName: "flick"
            anchors {
                top: header.bottom
                bottom: parent.bottom
            }
            width: parent.width
            clip: true
            interactive: !pinch.active
            contentWidth: body.enlarged > 1 ? body.slideWidth : width
            contentHeight: body.count * body.step + motion.reserved
            onContentXChanged: body.remember()
            onContentYChanged: body.remember()
            onContentHeightChanged: body.putBack()
            onMovementStarted: {
                body.shownLast = -1
                body.atHit = false
                hint.putAway()
            }
            onHeightChanged: {
                if (body.shownLast >= 0)
                    body.reveal(body.shownLast)
                body.revealCaret()
                if (body.atHit && !body.occupied && body.finder.fresh && body.finder.count > 0)
                    body.goToHit()
            }

            Touch {
                id: touch

                objectName: "touch"
                width: flick.contentWidth
                height: flick.contentHeight
                onTapped: body.tap(px, py)
                onHeld: holding = body.hold(px, py)
                onDragged: body.stretch(px, py)
            }
            Repeater {
                model: body.atOnce

                Item {
                    id: slide

                    readonly property int number: body.first + (index - body.first % body.atOnce + body.atOnce) % body.atOnce
                    readonly property real above: Math.floor(flick.contentY - y)
                    readonly property real leftOver: number === body.gapSlide ? body.cutAt : body.step
                    readonly property bool inReach: number < body.count && above < body.slideHeight + body.near && above + flick.height > -body.near

                    visible: number < body.count
                    x: flick.contentX
                    y: body.top(number)
                    width: flick.width
                    height: leftOver
                    clip: leftOver < body.step

                    Paper {
                        id: paper

                        objectName: "slide"
                        y: Math.max(0, Math.min(fullHeight, slide.above))
                        width: parent.width
                        height: Math.max(0, Math.min(fullHeight, slide.above + Math.ceil(flick.height)) - y)
                        document: slide.inReach ? body.document : null
                        page: slide.number
                        zoom: body.zoom
                        zooming: pinch.active
                        viewX: flick.contentX
                        viewY: y
                    }
                    Item {
                        id: slideTop

                        readonly property real at: 0
                        readonly property real size: 0

                        objectName: "slideTop"
                        x: -slide.x

                        function toView(y) {
                            return y
                        }

                        SearchMarks {
                            finder: body.finder
                            page: slide.number
                            within: Qt.rect(0, 0, body.slideWidth / body.zoom, body.slideHeight / body.zoom)
                            zoom: body.zoom
                            motion: slideTop
                            paper: paper
                        }
                    }
                    Label {
                        id: numberLabel

                        x: Theme.horizontalPageMargin
                        y: body.slideHeight
                        height: body.labelHeight
                        verticalAlignment: Text.AlignVCenter
                        font.pixelSize: Theme.fontSizeExtraSmall
                        color: Theme.secondaryColor
                        text: slide.number + 1
                    }
                    Label {
                        objectName: "isHidden"
                        anchors {
                            left: numberLabel.right
                            leftMargin: Theme.paddingLarge
                        }
                        y: body.slideHeight
                        height: body.labelHeight
                        verticalAlignment: Text.AlignVCenter
                        font.pixelSize: Theme.fontSizeExtraSmall
                        color: Theme.secondaryHighlightColor
                        //% "Hidden"
                        text: body.document.revision > 0 && body.document.isHidden(slide.number) ? qsTrId("office-slide-hidden") : ""
                    }
                    Label {
                        objectName: "hasNotes"
                        anchors {
                            right: parent.right
                            rightMargin: Theme.horizontalPageMargin
                        }
                        y: body.slideHeight
                        height: body.labelHeight
                        verticalAlignment: Text.AlignVCenter
                        font.pixelSize: Theme.fontSizeExtraSmall
                        color: body.noted === slide.number ? Theme.highlightColor : Theme.secondaryColor
                        //% "Notes"
                        text: body.document.revision > 0 && body.document.hasNotes(slide.number) ? qsTrId("office-slide-notes") : ""
                    }
                }
            }

            Item {
                id: sheet

                function toView(y) {
                    return y
                }

                objectName: "heldSlide"
                visible: body.held >= 0
                y: visible ? body.top(body.held) : 0
                width: body.slideWidth
                height: body.held === body.gapSlide ? Math.min(body.slideHeight, body.cutAt) : body.slideHeight
                clip: height < body.slideHeight

                Rectangle {
                    readonly property var area: body.on.frame

                    objectName: "frame"
                    visible: !!area
                    x: area ? area.x * body.zoom : 0
                    y: area ? area.y * body.zoom : 0
                    width: area ? area.width * body.zoom : 0
                    height: area ? area.height * body.zoom : 0
                    color: "transparent"
                    border {
                        width: Math.max(2, Theme.paddingSmall / 4)
                        color: Theme.highlightBackgroundColor
                    }
                }
                Repeater {
                    model: body.on.blanks || []

                    Label {
                        objectName: "blank"
                        x: modelData.area.x * body.zoom + Theme.paddingMedium
                        y: modelData.area.y * body.zoom
                        width: modelData.area.width * body.zoom - 2 * Theme.paddingMedium
                        height: modelData.area.height * body.zoom
                        verticalAlignment: Text.AlignVCenter
                        font.pixelSize: Math.min(Theme.fontSizeMedium, height * 0.7)
                        truncationMode: TruncationMode.Fade
                        color: "#808080"
                        text: body.nameOf(modelData.kind)
                    }
                }
                Areas {
                    id: marks

                    objectName: "marks"
                    list: body.selecting && body.document.start && body.document.end
                          ? body.document.marks(0, body.document.pageHeight(body.held)) : []
                    zoom: body.zoom
                    motion: sheet
                    color: ink.wash
                }
                Areas {
                    objectName: "composed"
                    list: body.inText && body.document.composed || []
                    zoom: body.zoom
                    motion: sheet
                    lineWidth: Math.max(2, Theme.paddingSmall / 3)
                    color: Theme.highlightBackgroundColor
                }
                KeyTarget {
                    id: keys

                    readonly property var area: body.inText ? body.document.caret : null

                    objectName: "keys"
                    x: area ? area.x * body.zoom : 0
                    y: area ? area.y * body.zoom : 0
                    width: Math.max(Math.floor(Theme.dp(2)), area ? area.width * body.zoom : 0)
                    height: area ? Math.max(2, area.height * body.zoom) : 0
                    document: body.document.number
                    active: body.inText
                    onActiveFocusChanged: {
                        if (activeFocus && body.visible)
                            Qt.inputMethod.show()
                    }

                    Caret {
                        objectName: "caret"
                        anchors.fill: parent
                        visible: body.inText && !body.selecting
                        color: ink.color
                        place: keys.area
                        blinks: body.writing && !caretHandle.held
                    }
                }
                Handle {
                    id: caretHandle

                    objectName: "caretHandle"
                    bare: true
                    window: body.appWindow
                    visible: held || kept || body.inText && !body.selecting
                    space: sheet
                    motion: sheet
                    zoom: body.zoom
                    area: keys.area
                    onTaken: {
                        Qt.inputMethod.commit()
                        body.document.grab(true)
                    }
                    onTapped: body.toggleTools()
                    onStayed: body.hold(px, body.top(body.held) + py)
                    onStretched: body.stretch(px, body.top(body.held) + py)
                    onMissed: body.tap(px, body.held * body.step + py)
                    onMovedTo: body.drag(px, py)
                }
                Handle {
                    id: startHandle

                    objectName: "startHandle"
                    above: true
                    visible: held || body.selecting
                    window: body.appWindow
                    eager: true
                    thin: startHandle.held || endHandle.held
                    ink: ink.color
                    space: sheet
                    motion: sheet
                    zoom: body.zoom
                    area: !body.selecting ? null : held ? body.movingEnd : endHandle.held ? body.fixedEnd : body.document.start
                    other: endHandle.area
                    onTaken: body.grab(false)
                    onMissed: body.tap(px, body.held * body.step + py)
                    onMovedTo: body.drag(px, py)
                }
                Handle {
                    id: endHandle

                    objectName: "endHandle"
                    visible: held || body.selecting
                    window: body.appWindow
                    eager: true
                    thin: startHandle.held || endHandle.held
                    ink: ink.color
                    space: sheet
                    motion: sheet
                    zoom: body.zoom
                    area: !body.selecting ? null : held ? body.movingEnd : startHandle.held ? body.fixedEnd : body.document.end
                    other: startHandle.area
                    onTaken: body.grab(true)
                    onMissed: body.tap(px, body.held * body.step + py)
                    onMovedTo: body.drag(px, py)
                }
            }
            Item {
                y: motion.at
                x: flick.contentX
                width: flick.width
                height: motion.size
                visible: gap.holdsNotes
                clip: true

                FoundNotes {
                    id: notes

                    objectName: "foundNotes"
                    width: parent.width
                }
            }
            Gap {
                id: gap

                property bool holdsNotes

                objectName: "gap"
                cutsPaper: false
                x: flick.contentX
                y: body.toolsAt
                width: flick.width
                height: motion.size
                visible: height > 0 && !holdsNotes

                SlideTools {
                    objectName: "tools"
                    width: parent.width
                    wide: body.turned
                    document: body.document
                    onPencil: body.typeHere()
                    onWrite: body.type()
                    onChanged: {
                        body.warned = false
                        body.seeking = true
                        body.startsAfter = name === "new" ? body.count : -1
                    }
                }
            }

            VerticalScrollDecorator { }
            HorizontalScrollDecorator { }
        }
        SlideHint {
            id: hint

            objectName: "hint"
            anchors.bottom: parent.bottom
        }
        PinchZoom {
            id: pinch

            objectName: "pinch"
            enabled: !startHandle.held && !endHandle.held && !caretHandle.held
            anchors.fill: flick
            flick: flick
            zoom: body.zoom
            least: body.fit
            most: body.fit * 5
            toPaper: function(x, y) {
                var slide = body.at(y)
                var inside = Math.min(y - body.top(slide), body.slideHeight)
                return { x: x / body.zoom, y: inside / body.zoom, slide: slide }
            }
            toContent: function(spot) { return { x: spot.x * body.zoom, y: body.top(spot.slide) + spot.y * body.zoom } }
            onActiveChanged: if (active) motion.arrive()
            onStretched: body.enlarged = to > body.fit * 1.01 ? to / body.fit : 1
        }
    }

    Timer {
        id: focusSettled

        interval: 1
        onTriggered: if (body.typesSoon) body.type()
    }
    Timer {
        id: afterTurn

        interval: 1
        onTriggered: body.revealHeld()
    }
    GapMotion {
        id: motion

        objectName: "motion"
        flick: flick
        fullSize: gap.holdsNotes ? notes.height : gap.fullHeight
        zoom: body.step
        inset: Math.min(body.step, flick.height / 2)
        room: body.toolsFit ? body.room : body.room + Math.max(0, motion.at - body.wordBottom())
        paperHeight: body.count * body.step
        onMovingChanged: {
            body.revealCaret()
            body.bringNote()
        }
        onSizeChanged: body.clearGap()
    }
}
