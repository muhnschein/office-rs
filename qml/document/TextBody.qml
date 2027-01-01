// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

Item {
    id: body

    property Document document: Document { }
    property Finder finder: Finder { }
    property string title
    property bool wide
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
    property bool warned
    property var heldSpot
    property bool arriving
    property bool pointing
    property var appWindow: typeof __silica_applicationwindow_instance === "undefined" ? null : __silica_applicationwindow_instance
    property real pulledFrom
    readonly property bool selecting: document.writing && document.selecting
    readonly property bool caretTools: (motion.open || motion.next >= 0) && tools.editing && !selecting && !tale
    readonly property bool pulling: startHandle.held || endHandle.held || caretHandle.held || caretHandle.kept || touch.holding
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
    property var tale: null
    property var shownTale: null
    readonly property var told: shownTale || ({})
    property int talePlace
    property int origin
    property real originInset
    property bool kept
    property bool placing
    property real insideGap
    property bool gapWasShown
    property bool gapWasWhole
    readonly property real tapReach: Theme.itemSizeExtraSmall / 2
    readonly property var taleAreas: tale && revision >= 0 ? document.shownAt(talePlace) : []
    readonly property real layoutWidth: document.layoutWidth
    readonly property bool occupied: writing || selecting || caretTools
    property bool atHit
    property bool searching

    signal zoomed(real to)
    signal searchAsked(string words)

    function isSame(one, other) {
        return one.x === other.x && one.y === other.y
    }

    function spot(px, py) {
        return { x: px / zoom, y: motion.toPaper(py) / zoom }
    }

    function tap(px, py) {
        if (waiting || motion.covers(py) || pageStack.busy)
            return
        var at = spot(px, py)
        if (!writing && !selecting && !caretTools && follows(at))
            return
        if (tale) {
            forget()
            return
        }
        write(at)
    }

    function follows(at) {
        var name = spareMark()
        var found = document.target(name, at.x, at.y, tapReach / zoom)
        if (!found.kind)
            return false
        if (found.kind !== "note")
            open(found, name)
        else if (tale && tale.kind === "note" && isSame(document.shownAt(name)[0], taleAreas[0]))
            forget()
        else
            tell(found, name)
        return true
    }

    function spareMark() {
        return [2, 3, 4].filter(function(name) { return name !== talePlace && name !== origin })[0]
    }

    function open(link, from) {
        if (link.kind !== "place") {
            pageStack.push(Qt.resolvedUrl("../pages/LinkDialog.qml"), { link: link })
            return
        }
        var start = document.shownAt(from)[0]
        var name = [2, 3, 4].filter(function(name) { return name !== from && name !== talePlace })[0]
        if (!document.bookmark(name, link.place)) {
            //% "This link leads to a place that isn't in the document"
            Notices.show(qsTrId("office-link-lost"), Notice.Long)
            return
        }
        origin = from
        originInset = start ? Math.max(0, motion.toView(start.y * zoom) - flick.contentY) : 0
        forgetAtOnce()
        show(name, motion.inset)
        tell({ kind: "back", title: document.titleAbove(from) }, name)
    }

    function goBack() {
        forgetAtOnce()
        show(origin, originInset)
    }

    function show(name, inset) {
        var place = document.shownAt(name)[0]
        if (!place)
            return
        leaveHit(place.y)
        scrollTo(place.y * zoom - inset)
    }

    function searchFrom() {
        if (!selecting)
            return position()
        return { page: 0, x: document.start.x, y: document.start.y + document.start.height / 2 }
    }

    function makeRoom() {
        rest()
        if (selecting)
            document.tap(document.start.x, document.start.y)
        if (caretTools)
            motion.close()
        tools.editing = false
        return true
    }

    function goToHit() {
        var area = finder.hit.areas[0]
        atHit = true
        if (finder.hit.inNote && openFoundNote(area))
            return
        forgetFound()
        bring(area.y, area.height)
    }

    function keepHit() {
        if (atHit && !occupied && finder.fresh && finder.count > 0)
            goToHit()
    }

    function openFoundNote(area) {
        var name = spareMark()
        var note = document.target(name, area.x + area.width / 2, area.y + area.height / 2, tapReach / zoom)
        if (note.kind !== "note")
            return false
        note.found = true
        note.paragraphs = finder.noteTexts()
        if (tale && tale.found && isSame(area, taleAreas[0])) {
            tale = note
            talePlace = name
            shownTale = note
            bringFound()
            return true
        }
        if (tale)
            forgetAtOnce()
        bring(area.y, area.height)
        tell(note, name)
        return true
    }

    function forgetFound() {
        if (tale && tale.found)
            forgetAtOnce()
    }

    function bring(y, height) {
        bringTo(motion.toView(y * zoom), motion.toView((y + height) * zoom))
    }

    function bringTo(top, bottom) {
        if (top < flick.contentY + Theme.paddingLarge || bottom > flick.contentY + flick.height - Theme.paddingLarge)
            scrollTo(top - flick.height / 3)
    }

    function bringFound() {
        if (!atHit || !tale || !tale.found || shownTale !== tale || !motion.open || motion.moving)
            return
        var line = gap.y + taleLoader.mapToItem(gap, 0, taleLoader.item.placeOf(finder.hit.paragraph, finder.hit.share)).y
        bringTo(line, line + Theme.itemSizeExtraSmall)
    }

    function goToTitle(index) {
        var title = titles()[index]
        rest()
        if (tale)
            forgetAtOnce()
        if (!title)
            return
        leaveHit(title.y)
        scrollTo(motion.toView(title.y * zoom) - motion.inset)
    }

    function leaveHit(y) {
        atHit = false
        finder.goOnFrom(0, 0, y)
    }

    function titles() {
        return document.titles()
    }

    function titleInView(titles) {
        var top = position().y + document.headroom
        return titles.filter(function(title) { return title.y <= top }).length - 1
    }

    function tell(wanted, name) {
        tale = wanted
        talePlace = name
        var cut = gapPlace()
        if (motion.size === 0 || Math.abs(cut - motion.at) < 1)
            shownTale = tale
        motion.openAt(cut)
    }

    function forget() {
        tale = null
        motion.close()
    }

    function forgetAtOnce() {
        tale = null
        motion.reset()
        shownTale = null
    }

    function write(at) {
        warned = false
        pointing = false
        Qt.inputMethod.commit()
        document.tap(at.x, at.y)
        type()
    }

    function hold(px, py) {
        if (waiting || motion.covers(py))
            return false
        var at = spot(px, py)
        warned = false
        pointing = false
        rest()
        tools.editing = !document.isFixed()
        tale = null
        motion.close(py > motion.at)
        pullFrom(py)
        arriving = true
        document.holdWord(at.x, at.y)
        heldSpot = at
        return true
    }

    function follow(px, py) {
        var at = spot(px, py)
        if (touch.holding || caretHandle.kept)
            document.stretch(at.x, at.y)
        else
            document.drag(at.x, at.y)
    }

    function pull(px, py, finger, travelled) {
        follow(px, py)
        var y = finger - flick.contentY
        scroller.px = px
        scroller.py = py
        scroller.speed = towardsEdge(y, travelled === undefined ? y - pulledFrom : travelled)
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
        forget()
        keys.forceActiveFocus()
        Qt.inputMethod.show()
    }

    function toggleTools() {
        if (motion.open) {
            type()
            return
        }
        if (document.isFixed())
            return
        warned = false
        rest()
        tools.editing = true
        motion.openAt(gapPlace())
    }

    function rest() {
        if (!writing)
            return
        Qt.inputMethod.commit()
        keys.focus = false
        Qt.inputMethod.hide()
    }

    function reason(problem) {
        if (problem === "other format") {
            //% "Only docx and odt files can be edited"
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

    function bottomOf(areas) {
        return areas.reduce(function(lowest, area) { return Math.max(lowest, area.y + area.height) }, 0)
    }

    function lowest() {
        if (tale)
            return bottomOf(taleAreas)
        var end = selecting ? document.end : document.caret
        var bottom = end.y + end.height
        return selecting ? Math.max(bottom, bottomOf(document.marks(end.y, bottom))) : bottom
    }

    function gapPlace() {
        return lowest() * zoom
    }

    function point(at) {
        if (document.isFixed()) {
            write(at)
            return
        }
        pointing = true
        document.tap(at.x, at.y)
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
        if (dragging || stretching || waiting || document.moving)
            return
        var wanted = unfolding
        var held = heldSpot
        unfolding = false
        if (wanted)
            heldSpot = undefined
        if (wanted && held && !holdsWord()) {
            point(held)
            return
        }
        if (pointing && !selecting) {
            pointing = false
            tools.editing = true
            motion.openAt(gapPlace())
            return
        }
        if (tale && (selecting || taleAreas.length === 0))
            forget()
        if (!selecting && !tale && (writing || !caretTools)) {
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
        if (!stretching && !arrived() && pinch.held) {
            stretchedZoom = asked
            stretching = true
            pinch.seenAt = pinch.toContent(pinch.held).y - flick.contentY
        }
        var gapBefore = shownGapAt
        var viewBefore = stretching ? pinch.toContent(pinch.held).y - pinch.seenAt : flick.contentY
        oldGapAt = gapBefore / zoom
        waiting = !undrawn
        if (!stretching) {
            motion.arrive()
            if (motion.open)
                motion.cut = gapPlace() / zoom
            putBack(document.kept())
            oldGapAt = (gapBefore - viewBefore + flick.contentY) / zoom
            return
        }
        if (selecting || caretTools || taleAreas.length > 0)
            motion.cut = gapPlace() / zoom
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

    function position() {
        return { page: 0, x: 0, y: motion.toPaper(flick.contentY) / zoom }
    }

    function moveTo(page, x, y) {
        scrollTo(motion.toView(y * zoom))
        keep()
    }

    function turning() {
        if (!stretching)
            keep()
        else if (!pinch.active)
            pinch.hold(0, 0)
    }

    function putBack(place) {
        if (place.y !== undefined)
            scrollTo(insideGap > 0 ? motion.at + Math.min(insideGap, motion.size) : motion.toView(place.y * zoom))
        if (gapWasShown && motion.open && !(tale && motion.inSight()))
            scrollTo(motion.shownFrom(flick.contentY))
        else if (gapWasWhole && motion.open)
            scrollTo(Math.max(flick.contentY, motion.lowestView()))
        kept = true
    }

    function keep() {
        if (stretching || kept)
            return
        document.keep(0, 0, position().y)
        insideGap = motion.covers(flick.contentY) ? flick.contentY - motion.at : 0
        gapWasShown = motion.inSight()
        gapWasWhole = motion.isWhole()
        kept = true
    }

    function noticeScroll() {
        var end = Math.max(0, flick.contentHeight - flick.height)
        if (placing || motion.fitting || Math.abs(flick.contentY - end) < 1)
            return
        kept = false
        if (!arrived())
            keep()
    }

    function scrollTo(y) {
        var end = Math.max(flick.height, Math.ceil(document.pageHeight(0) * zoom)) + motion.reserved - flick.height
        kept = false
        placing = true
        flick.contentY = Math.max(0, Math.min(end, Math.round(y)))
        placing = false
    }

    function settle() {
        stretching = false
        flick.contentX = 0
        refold()
    }

    onLayoutWidthChanged: if (!stretching) keep()
    onWaitingChanged: refold()
    onWidthChanged: {
        if (!stretching)
            pinch.held = undefined
        keep()
        turned.restart()
    }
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

    Ink {
        id: ink

        text: body.document.look ? body.document.look.color || "" : ""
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
            body.showMarkers()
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
    Connections {
        target: body.finder
        onChosen: body.goToHit()
        onChanged: {
            if (body.finder.active && body.finder.fresh && body.finder.count === 0)
                body.forgetFound()
        }
        onActiveChanged: {
            if (!body.finder.active && body.tale && body.tale.found)
                body.forget()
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
            note: body.document.note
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
            onUsed: {
                if (body.tale)
                    body.forget()
                body.seeking = true
            }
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
            onMovementStarted: body.atHit = false
            onHeightChanged: {
                body.keep()
                turned.restart()
                body.reveal()
                body.keepHit()
            }
            onContentYChanged: {
                body.noticeScroll()
                if (body.stretching && moving && !pinch.active)
                    pinch.hold(width / 2, height / 2)
            }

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
                    onDragged: body.pull(px, py, py)
                }
                SearchMarks {
                    finder: body.finder
                    within: Qt.rect(0, body.firstBand * body.band, paper.fullWidth / body.zoom, 3 * body.band)
                    zoom: body.zoom
                    motion: motion
                    paper: paper
                    shown: !body.waiting
                }
                Areas {
                    objectName: "marks"
                    shown: !body.waiting
                    list: body.marks
                    zoom: body.zoom
                    motion: motion
                    color: ink.wash
                }
                Areas {
                    objectName: "taleMarks"
                    shown: !body.waiting
                    list: body.taleAreas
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
                    width: Math.floor(Theme.dp(2))
                    height: area ? area.height * body.zoom : 0
                    document: body.document.number
                    active: body.document.writing
                    onActiveFocusChanged: {
                        if (activeFocus && body.visible)
                            Qt.inputMethod.show()
                    }

                    Caret {
                        objectName: "caret"
                        anchors.fill: parent
                        visible: (body.writing || body.caretTools || caretHandle.held) && !body.selecting && !body.waiting
                        color: ink.color
                        place: keys.area
                        blinks: body.writing && !caretHandle.held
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
                        wide: body.wide
                        height: body.shownTale ? 0 : implicitHeight
                        visible: !body.shownTale
                        document: body.document
                        onWrite: body.type()
                        onSearch: body.searchAsked(words)
                    }
                    Item {
                        width: parent.width
                        height: taleLoader.item ? taleLoader.item.height : 0

                        Loader {
                            id: taleLoader

                            objectName: "tale"
                            width: parent.width
                            sourceComponent: ({ note: noteTools, back: backTools })[body.told.kind] || null
                        }
                    }
                }
                Handle {
                    id: caretHandle

                    objectName: "caretHandle"
                    bare: true
                    window: body.appWindow
                    visible: held || kept || body.caretTools || body.writing && !body.selecting
                    opacity: body.waiting ? 0 : 1
                    enabled: !body.waiting
                    space: space
                    motion: motion
                    zoom: body.zoom
                    area: keys.area
                    onTaken: {
                        Qt.inputMethod.commit()
                        body.pullFrom(finger.y)
                        body.document.grab(true)
                    }
                    onHeldChanged: {
                        if (!held && !body.writing)
                            body.type()
                    }
                    onStayed: body.hold(px, py)
                    onStretched: body.pull(px, py, py)
                    onTapped: body.toggleTools()
                    onMissed: body.tap(px, py)
                    onMovedTo: body.pull(px, py, finger.y, travelled)
                }
                Handle {
                    id: startHandle

                    objectName: "startHandle"
                    above: true
                    window: body.appWindow
                    eager: true
                    thin: startHandle.held || endHandle.held
                    ink: ink.color
                    visible: held || body.selecting
                    opacity: body.waiting ? 0 : 1
                    enabled: !body.waiting
                    space: space
                    motion: motion
                    zoom: body.zoom
                    area: !body.selecting ? null : held ? body.heldEnd : endHandle.held ? body.fixedEnd : body.document.start
                    other: endHandle.area
                    onTaken: {
                        body.pullFrom(finger.y)
                        body.grab(false)
                    }
                    onMissed: body.tap(px, py)
                    onMovedTo: body.pull(px, py, finger.y, travelled)
                }
                Handle {
                    id: endHandle

                    objectName: "endHandle"
                    room: motion.open ? gap.paperAbove : Theme.itemSizeSmall
                    window: body.appWindow
                    eager: true
                    thin: startHandle.held || endHandle.held
                    ink: ink.color
                    visible: held || body.selecting
                    opacity: body.waiting ? 0 : 1
                    enabled: !body.waiting
                    space: space
                    motion: motion
                    zoom: body.zoom
                    area: !body.selecting ? null : held ? body.heldEnd : startHandle.held ? body.fixedEnd : body.document.end
                    other: startHandle.area
                    onTaken: {
                        body.pullFrom(finger.y)
                        body.grab(true)
                    }
                    onMissed: body.tap(px, py)
                    onMovedTo: body.pull(px, py, finger.y, travelled)
                }
            }

            VerticalScrollDecorator { }
        }
        PinchZoom {
            id: pinch

            objectName: "pinch"
            enabled: !startHandle.held && !endHandle.held && !caretHandle.held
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

    Binding {
        target: body.document
        property: "headroom"
        value: (motion.inset + Theme.paddingLarge) / body.zoom
    }

    GapMotion {
        id: motion

        objectName: "motion"
        flick: flick
        zoom: body.zoom
        inset: Theme.itemSizeMedium
        room: Math.max(flick.height, (body.width > Screen.width ? Screen.width : Screen.height) - header.height)
        paperHeight: paper.fullHeight
        onOpenChanged: body.kept = false
        onMovingChanged: {
            body.reveal()
            body.bringFound()
        }
        onSizeChanged: {
            if (size === 0)
                body.shownTale = body.tale
        }
    }
    Component {
        id: noteTools

        NoteTools {
            label: body.told.label || ""
            paragraphs: body.told.paragraphs || []
            links: body.told.links || []
            found: !!body.told.found
            onOpened: body.open(link, body.talePlace)
        }
    }
    Component {
        id: backTools

        BackTools {
            title: body.told.title || ""
            onClicked: body.goBack()
        }
    }
    Timer {
        id: turned

        interval: 1
        onTriggered: {
            if (!body.kept || body.stretching || !body.arrived())
                return
            motion.arrive()
            body.putBack(body.document.kept())
        }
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
