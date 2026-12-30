// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var turned: null
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")

    function stretch(body, by, px, py) {
        var fingers = Find.named(body, "fingers")
        fingers.began(px, py)
        fingers.moved(by, px, py)
        return fingers
    }

    function near(found, wanted, what) {
        Find.same(Math.abs(found - wanted) <= 1, true, what + " (" + found + ", expected " + wanted + ")")
    }

    function comesBack(body, page, x, y, what) {
        body.moveTo(page, x, y)
        var at = body.position()
        Find.same([at.page, Math.round(at.x), Math.round(at.y)].join(" "), [page, x, y].join(" "), what)
    }

    function checkPlaces(page, body) {
        var flick = Find.named(body, "flick")
        if (!turned) {
            comesBack(body, 0, 0, 100, "place in a letter")
            body.moveTo(0, 0, 1e6)
            Find.same(Math.round(flick.contentY), Math.round(flick.contentHeight - flick.height), "scroll position past the end of a letter")
            comesBack(body, 0, 0, 0, "start of a letter")
            Find.same(flick.contentY, 0, "scroll position at the start of a letter")
            turned = { step: 0, zoom: body.zoom }
            holdLine(body, 400)
            turn(page, body, 960, 540)
            return false
        }
        if (body.stretching || !body.arrived())
            return false
        if (turned.step === 8) {
            body.moveTo(0, 0, 0)
            Find.named(body, "view").whole(body.revision)
            turned = null
            return true
        }
        var y = body.position().y
        var steps = ["turning", "turning back", "a pinch in the middle of turning", "scrolling and turning back",
            "a turn and a swipe", "turning back in the lower half", "a pinch and a turn at once", "turning back at the end"]
        var slack = [2, 6, 7].indexOf(turned.step) < 0 ? 0 : 20
        var ends = [textTo(body, 0, y + 1 - slack), textTo(body, 1000, y + 1 + slack)]
        var atEnd = turned.step === 7 && Math.abs(flick.contentHeight - flick.height - flick.contentY) <= 1
        Find.same(ends[0] <= turned.letters && (atEnd || turned.letters <= ends[1]), true, "letter " + turned.letters + " on top after " + steps[turned.step] + ", in " + ends.join(" to "))
        var paper = Math.ceil(body.document.pageHeight(0) * body.zoom)
        Find.same(flick.contentHeight, paper, "height to scroll after " + steps[turned.step])
        if (turned.step === 0) {
            turn(page, body, 540, 960)
        } else if (turned.step === 1) {
            turn(page, body, 960, 540)
            stretch(body, 1.2, 100, 200).ended()
            stretch(body, 1 / 1.2, 100, 200).ended()
        } else if (turned.step === 2) {
            holdLine(body, 600)
            turn(page, body, 540, 960)
            body.wrapped(body.pageWidth + 10)
            Find.same(body.stretching, false, "page stretched by news of a width no longer asked for")
        } else {
            checkLower(page, body)
        }
        ++turned.step
        return false
    }

    function checkLower(page, body) {
        var flick = Find.named(body, "flick")
        if (turned.step === 3) {
            page.textZoom = turned.zoom
            turn(page, body, 960, 540)
            flick.contentY += 300
            body.scrolled()
            noteTop(body)
        } else if (turned.step === 4) {
            holdLine(body, 0.8 * body.document.pageHeight(0))
            var y = body.position().y
            turn(page, body, 540, 960)
            Find.same(body.position().y, y, "place on the page before turning while it is still shown")
        } else if (turned.step === 5) {
            holdLine(body, 600)
            stretch(body, 1.2, 100, 900).ended()
            Find.same(body.stretching, true, "page stretched when the phone turns")
            turn(page, body, 960, 540)
        } else if (turned.step === 6) {
            body.moveTo(0, 0, 1e6)
            turn(page, body, 540, 960)
        } else {
            page.textZoom = 100
            near(body.zoom, page.width / body.leastPageWidth, "zoom of text as large as it gets")
            page.textZoom = turned.zoom
        }
    }

    function noteTop(body) {
        turned.letters = textTo(body, body.pageWidth / 2, body.position().y + 1)
    }

    function textTo(body, x, y) {
        return body.document.place(0, 40, 40, x, y).text.length
    }

    function holdLine(body, from) {
        var held = {}
        for (var y = from; !held.areas; y += 5)
            held = body.document.place(0, 106, y, 106, y)
        body.moveTo(0, 0, held.areas[0].y + 1)
    }

    function turn(page, body, width, height) {
        noteTop(body)
        page.orientationTransitionRunning = true
        page.height = height
        page.width = width
        page.orientationTransitionRunning = false
    }

    function look() {
        var body = page.ready ? Find.named(page, "body").item : null
        reachedEnd = !!body && checkPlaces(page, body)
    }

    DocumentPage {
        id: page

        visible: true
        width: 540
        height: 960
        path: root.folder + "letter.docx"
        fileName: "letter.docx"
    }
    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: root.look()
    }
}
