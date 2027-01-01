// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int done
    property int stepBefore
    property real zoomBefore
    property real placeBefore
    property real widthBefore
    property real gapPlace
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property Item page: pageStack.currentPage
    property Item body
    property Item flick
    property Item motion
    property QtObject file
    readonly property var steps: [
        { until: opened, check: holdWord },
        { until: gapOpen, check: stretchHeldWord },
        { until: wrapped, check: oldPictureStaysWhole },
        { until: wrapped, check: heldWordStays },
        { until: wrappedUnderFingers, check: gapStaysUnderFingers },
        { until: wrapped, check: letGoOfWord },
        { until: gapShut, check: stretchToLargest },
        { until: wrapped, check: shrinkAtTheEnd },
        { until: wrapped, check: endStays },
        { until: answered, check: stretchWhileWriting },
        { until: wrapped, check: placeWinsOverCaret },
        { until: wider, check: oldPictureStaysAfterTurning },
        { until: gapShut, check: openToolsAtCaret },
        { until: toolsOpen, check: stretchWithToolsAtCaret },
        { until: wrapped, check: toolsFollowCaret },
        { until: wider, check: toolsStayInSightAfterTurning }
    ]

    function near(found, wanted, what) {
        Find.same(Math.abs(found - wanted) <= 1, true, what + " (" + found + ", expected " + wanted + ")")
    }

    function stretch(by) {
        var fingers = Find.named(body, "fingers")
        fingers.began(100, 200)
        fingers.moved(by, 100, 200)
        return fingers
    }

    function answered() {
        return file.lastStep > stepBefore && !file.moving && !motion.moving
    }

    function gapOpen() {
        return answered() && motion.open
    }

    function gapShut() {
        return answered() && !motion.open
    }

    function wrapped() {
        return !body.stretching && body.arrived() && !motion.moving
    }

    function send(act) {
        stepBefore = file.lastStep
        act()
    }

    function opened() {
        var found = page ? Find.named(page, "body") : null
        if (!found || !found.item || !found.item.document.writing || pageStack.busy)
            return false
        body = found.item
        flick = Find.named(body, "flick")
        motion = Find.named(body, "motion")
        file = body.document
        return true
    }

    function holdWord() {
        flick.contentY = 400 * body.zoom
        zoomBefore = body.zoom
        send(function() {
            body.hold(60 * body.zoom, 440 * body.zoom)
            body.letGo()
        })
    }

    function stretchHeldWord() {
        var gapBefore = motion.at
        var fingers = stretch(1.4)
        near(motion.at, gapBefore * 1.4, "gap at its line while two fingers are down")
        near(body.zoom / zoomBefore * 100, 140, "text size while two fingers are down, in percent")
        Find.same(page.backNavigation, false, "back swipe during a pinch")
        Find.same(flick.interactive, false, "scrolling during a pinch")
        placeBefore = file.start.y * body.zoom - flick.contentY
        gapPlace = motion.at - flick.contentY
        fingersStayOverTools()
        fingers.ended()
        Find.same(body.stretching, true, "large page shown until the text is wrapped anew")
        Find.same(motion.open, true, "gap during a pinch")
        body.unfolding = true
        body.refold()
        Find.same(body.unfolding, true, "gap waits for the text wrapped anew")
    }

    function fingersStayOverTools() {
        var pinch = Find.named(body, "pinch")
        var place = pinch.toContent(pinch.held).y
        var cut = motion.cut
        motion.cut = cut + 0.01
        near(pinch.toContent(pinch.held).y, place, "fingers over the tools after a rounding error")
        motion.cut = cut
    }

    function oldPictureStaysWhole() {
        var gap = Find.named(body, "gap")
        var view = Find.named(body, "view")
        var handle = Find.named(body, "endHandle")
        near(gap.y - flick.contentY, gapPlace, "gap on screen while the old picture is shown")
        Find.same(handle.opacity, 0, "handle on the old picture")
        Find.same(Find.named(body, "marks").shown, false, "marks on the old picture")
        body.unfolding = true
        body.refold()
        Find.same(body.unfolding, true, "gap waits for the new picture")
        body.tap(1, 1)
        Find.same(file.moving, false, "tap on the old picture")
        Find.same(body.hold(60 * body.zoom, 20 * body.zoom), false, "hold on the old picture")
        view.whole(body.revision - 1)
        Find.same(handle.opacity, 0, "handle after late news of an older picture")
        view.whole(body.revision)
        Find.same(handle.opacity, 1, "handle once the new picture is there")
        Find.same(Find.named(body, "marks").shown, true, "marks once the new picture is there")
        Find.same(body.unfolding, false, "gap placed once the new picture is there")
        near(gap.y, motion.at, "gap once the new picture is there")
    }

    function heldWordStays() {
        near(body.zoom / zoomBefore * 100, 140, "text size after the pinch, in percent")
        near(body.pageWidth * body.zoom, page.width, "width of the text wrapped anew")
        Find.same(flick.contentX, 0, "sideways place after the pinch")
        Find.same(file.selecting, true, "word held after the pinch")
        Find.same(motion.open, true, "gap after the pinch")
        near(motion.at, body.lowest() * body.zoom, "gap below the held word")
        var place = file.start.y * body.zoom - flick.contentY
        Find.same(Math.abs(place - placeBefore) < 40 * body.zoom, true, "held word stays near its place on screen (" + place + ", before " + placeBefore + ")")
        Find.same(page.backNavigation, true, "back swipe after the pinch")
        widthBefore = body.pageWidth
        stretch(1.2).ended()
        stretch(1.05)
    }

    function wrappedUnderFingers() {
        return body.pageWidth !== widthBefore
    }

    function gapStaysUnderFingers() {
        Find.same(body.stretching, true, "text still follows the fingers after it was wrapped")
        near(motion.at, body.lowest() * body.zoom, "gap below the held word under the fingers")
        Find.named(body, "fingers").ended()
    }

    function letGoOfWord() {
        Find.named(body, "view").whole(body.revision)
        Find.same(motion.open, true, "gap after the second pinch")
        zoomBefore = body.zoom / 1.4
        send(function() { body.tap(40 * body.zoom, 40 * body.zoom) })
    }

    function stretchToLargest() {
        body.rest()
        stretch(100).ended()
        near(body.stretchedZoom, page.width / body.leastPageWidth, "largest text")
        stretch(page.width / body.pageWidth / body.zoom).ended()
        Find.same(body.stretching, false, "waiting after a pinch back to the size on screen")
        near(page.textZoom / zoomBefore * 100, 140, "size asked for after a pinch back, in percent")
    }

    function shrinkAtTheEnd() {
        flick.contentY = flick.contentHeight - flick.height
        stretch(0.5).ended()
    }

    function endStays() {
        near(body.zoom / zoomBefore * 100, 70, "size of smaller text, in percent")
        var pinch = Find.named(body, "pinch")
        var place = pinch.toContent(pinch.held).y - pinch.seenAt
        near(flick.contentY, Math.max(0, Math.min(place, flick.contentHeight - flick.height)), "place of the held line in smaller text")
        body.scrollTo(1e9)
        near(flick.contentY, Math.max(0, flick.contentHeight - flick.height), "farthest place in the text")
        flick.contentY = 0
        Find.named(body, "view").whole(body.revision)
        send(function() { body.tap(40 * body.zoom, 40 * body.zoom) })
    }

    function stretchWhileWriting() {
        Find.same(body.writing, true, "writing after a tap")
        flick.contentY = 1000 * body.zoom
        stretch(1.5).ended()
    }

    function placeWinsOverCaret() {
        Find.same(body.writing, true, "writing after a pinch")
        Find.same(flick.contentY > 500 * body.zoom, true, "place under the fingers kept with the caret out of sight")
        Find.named(body, "view").whole(body.revision)
        Find.same(Find.named(body, "caret").visible, true, "caret once the new picture is there")
        widthBefore = body.pageWidth
        page.width = 700
    }

    function wider() {
        return body.pageWidth !== widthBefore && wrapped()
    }

    function oldPictureStaysAfterTurning() {
        Find.same(body.waiting, true, "marks wait after the page became wider")
        Find.same(Find.named(body, "caret").visible, false, "caret on the page before turning")
        Find.named(body, "view").whole(body.revision)
        Find.same(body.waiting, false, "marks wait once the wider page is there")
        body.wrapped(body.pageWidth, body.revision)
        Find.same(body.waiting, true, "marks wait while the page is drawn")
        file.undrawn()
        Find.same(body.waiting, false, "marks wait when nothing is drawn any more")
        body.wrapped(body.pageWidth, body.revision)
        Find.same(body.waiting, false, "marks wait for a page that will not be drawn")
        body.undrawn = false
        send(function() { body.tap(40 * body.zoom, 1000 * body.zoom) })
    }

    function openToolsAtCaret() {
        body.toggleTools()
    }

    function toolsOpen() {
        return motion.open && !motion.moving
    }

    function stretchWithToolsAtCaret() {
        stretch(1.4).ended()
    }

    function toolsFollowCaret() {
        Find.same(body.waiting, true, "marks wait after a pinch with the tools at the caret")
        near(motion.at, (file.caret.y + file.caret.height) * body.zoom, "tools right below the caret's line after a pinch")
        Find.named(body, "view").whole(body.revision)
        flick.contentY = Math.max(0, motion.at + motion.size - flick.height)
        widthBefore = body.pageWidth
        page.height = 500
        page.width = 900
    }

    function toolsStayInSightAfterTurning() {
        Find.same(flick.contentY <= motion.at && motion.at + motion.size <= flick.contentY + flick.height, true, "tools in sight after turning")
    }

    function look() {
        if (!steps[done].until())
            return
        steps[done].check()
        done += 1
        reachedEnd = done === steps.length
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/DocumentPage.qml")
    Component.onCompleted: {
        page.width = 540
        page.height = 960
        page.fileName = "letter.docx"
        page.path = folder + "letter.docx"
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: window.look()
    }
}
