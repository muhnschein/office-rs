// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int done
    property string fileName: "guide.docx"
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property Item current: pageStack.currentPage
    property Item page
    property Item body
    property Item motion
    property Item flick
    property QtObject file
    property var spots: ({})
    property real scrollBefore
    property var steps: []

    function shown() {
        var found = current ? Find.named(current, "body") : null
        if (!found || !found.item || pageStack.busy)
            return false
        page = current
        body = found.item
        motion = Find.named(body, "motion")
        flick = Find.named(body, "flick")
        file = body.document
        return true
    }

    function opened() {
        if (!shown() || !file.writing)
            return false
        findSpots()
        return true
    }

    function findSpots() {
        var found = {}
        for (var y = 2; y < file.pageHeight(0); y += 8) {
            for (var x = 4; x < file.pageWidth(0); x += 10) {
                var one = file.target(9, x, y, 4)
                var key = one.kind === "note" ? "note" + one.label : one.kind === "web" && one.named ? "odd" : one.kind
                if (key === "place")
                    key += one.place
                if (one.kind && !found[key])
                    found[key] = { x: x, y: y }
            }
        }
        spots = found
    }

    function tap(name) {
        if (!spots[name])
            console.error("FAILED: nothing found to tap for " + name)
        body.tap(spots[name].x * body.zoom, motion.toView(spots[name].y * body.zoom))
    }

    function gapOpen() {
        return motion.open && !motion.moving && motion.size === motion.fullSize
    }

    function gapShut() {
        return !motion.open && !motion.moving && motion.reserved === 0
    }

    function dialogShown() {
        return current !== page && !!Find.named(current, "linkQuestion") && !pageStack.busy
    }

    function backOnPage() {
        return current === page && !pageStack.busy
    }

    function contentsShown() {
        return current !== page && !!Find.named(current, "titles") && !pageStack.busy
    }

    function writing() {
        return body.writing && !file.moving && gapShut()
    }

    function laidOutAgain() {
        return Math.abs(file.pageWidth(0) - file.layoutWidth) < 1 && !body.waiting && !motion.moving
    }

    function words(name) {
        var found = Find.named(current, name)
        return found && found.visible ? found.text : ""
    }

    function isColor(one, other) {
        return String(one) === String(other)
    }

    function openNoteAgain() {
        Find.same(body.tale, null, "note once its gap is shut")
        Find.same(body.taleAreas.length, 0, "marks once the gap is shut")
        Find.same(body.shownTale, null, "note kept once its gap is shut")
        tap("note1")
    }

    function headerGivesWay(view) {
        var header = Find.named(body, "header")
        var bar = Find.named(page, "searchBar")
        var height = page.height
        Find.same([bar.visible, header.folded, header.height === header.fullHeight].join(), "true,false,true", "header with room for it")
        page.height = bar.height + header.fullHeight + Theme.itemSizeExtraSmall
        Find.same([header.folded, header.height, header.visible].join(), "true,0,false", "header without room for it")
        Find.same(Find.named(body, "strip").visible, false, "undo without room for the header")
        Find.same(view.height >= Theme.itemSizeExtraSmall, true, "room for the document above the search")
        bar.open = false
        Find.same(header.folded, false, "header once the search is closed")
        bar.open = true
        page.height = height
        Find.same(header.folded, false, "header once there is room again")
    }

    function look() {
        if (body && body.waiting)
            Find.named(body, "view").whole(body.revision)
        if (!steps[done].until() || steps[done].check() === false)
            return
        done += 1
        reachedEnd = done === steps.length
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/DocumentPage.qml")
    Component.onCompleted: {
        pageStack.currentPage.width = 540
        pageStack.currentPage.height = 960
        pageStack.currentPage.fileName = fileName
        pageStack.currentPage.path = folder + fileName
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: window.look()
    }
}
