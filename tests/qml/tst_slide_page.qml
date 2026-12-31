// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    readonly property string path: Qt.resolvedUrl("../documents/notes.pptx").toString().replace("file://", "")
    readonly property url slidePage: Qt.resolvedUrl("../../qml/pages/SlidePage.qml")

    QtObject {
        id: pageStack

        property string pushed
        property int from: -1
        property int left

        function push(page, properties) {
            pushed = page.toString()
            from = properties.from
            shown.setSource(page, { width: 540, height: 960, document: properties.document, from: from })
            return shown.item
        }
        function pop() {
            ++left
        }
    }

    function checkList(list) {
        var slides = Find.named(list, "flick").contentItem.children
        var marks = []
        for (var i = 0; i < slides.length; ++i) {
            var mark = Find.named(slides[i], "hasNotes")
            if (mark && slides[i].number < 3)
                marks[slides[i].number] = mark.text
        }
        Find.same(marks.join(), ",Notes,Notes", "slides marked as having notes")
        var touch = Find.named(list, "touch")
        touch.tapped(10, list.top(1) + 5)
        Find.same(pageStack.pushed, slidePage.toString(), "page behind a tapped slide")
        Find.same(pageStack.from, 1, "tapped slide")
        var flick = Find.named(list, "flick")
        flick.contentY = 0
        touch.tapped(10, list.top(2) + 5)
        Find.same(flick.contentY, 0, "place of the list below a slide just opened")
        list.width = 960
        Find.same(flick.contentY, list.top(2) + list.slideHeight - flick.height, "tapped slide in sight after the page was turned")
        list.width = 540
        flick.movementStarted()
        flick.contentY = 0
        touch.tapped(10, list.top(1) + 5)
        var pager = Find.named(shown.item, "pager")
        pager.moveTo(3, PagedView.Immediate)
        Find.same(shown.item.current, 4, "slide after a move")
        Find.same(flick.contentY, list.top(4) + list.slideHeight - flick.height, "last slide in sight below the full screen")
        list.reveal(3)
        Find.same(flick.contentY, list.top(4) + list.slideHeight - flick.height, "place when the slide is in sight already")
        list.reveal(1)
        Find.same(flick.contentY, list.top(1), "place of a slide further up")
        Find.same(Find.named(list, "header").y, 0, "place of the title while slides scroll")
        list.width = 960
        Find.same(flick.contentY, list.top(4) + list.slideHeight - flick.height, "last slide in sight after the page was turned")
        list.width = 540
        flick.movementStarted()
        list.reveal(0)
        list.width = 960
        list.width = 540
        Find.same(flick.contentY, 0, "place after turning once the list was scrolled")
        pager.moveTo(0, PagedView.Immediate)
        pager.moveTo(3, PagedView.Immediate)
        list.enlarged = 5
        list.enlarged = 1
        flick.contentY = 0
        list.width = 960
        list.width = 540
        Find.same(flick.contentY, 0, "place after turning once the list was enlarged")
        list.enlarged = 5
        list.reveal(1)
        Find.same(flick.contentY, list.top(1), "place of a slide taller than the screen")
        list.enlarged = 1
    }

    function checkPage(page) {
        var pager = Find.named(page, "pager")
        var bar = Find.named(page, "bar")
        pager.moveTo(1, PagedView.Immediate)
        Find.same(pager.count, 4, "slides without the hidden one")
        Find.same(bar.text, "Slide 2 of 5", "place in the slides")
        var body = pager.currentItem
        Find.same(body.width, 540, "width of a slide on the full screen")
        Find.same(body.mapToItem(page, 0, 0).x, 0, "left edge of a resting slide")
        Find.same(pager.width > body.width, true, "black between two slides")
        Find.same(bar.open, false, "bar before a tap")
        Find.named(body, "touch").tapped(1, 1)
        Find.same(bar.open, true, "bar after a tap")
        Find.named(body, "reading").tapped(1, 1)
        Find.same(bar.open, false, "bar after a tap on the notes")
        Find.named(bar, "close").clicked(null)
        Find.same(pageStack.left, 1, "times the page was closed")
        Find.same(body.withNotes, true, "notes on an upright page")
        pager.moveTo(2, PagedView.Immediate)
        Find.same(bar.text, "Slide 4 of 5", "place after the hidden slide")
        shown.setSource(slidePage, { width: 540, height: 960, document: file, from: 2 })
        Find.same(Find.named(shown.item, "pager").count, 5, "slides when a hidden one was tapped")
        Find.same(Find.named(shown.item, "bar").text, "Slide 3 of 5", "place of a hidden slide")
    }

    function checkBodies() {
        var paper = Find.named(upright, "paper")
        var notes = Find.named(upright, "notes")
        Find.same(notes.visible, true, "notes beside an upright slide")
        Find.same(notes.count, 8, "paragraphs of the notes")
        Find.same(paper.width, 540, "width of an upright slide")
        Find.same(notes.y, paper.y + paper.height, "start of the notes")
        Find.same(notes.interactive, true, "long notes scroll")
        Find.same(Find.named(notes.contentItem, "paragraph").textFormat, Text.PlainText, "format of the notes")
        var low = Find.named(squat, "paper")
        Find.same(low.height <= 200, true, "notes keep half of a low page")
        Find.same(Find.named(turned, "notes").visible, false, "notes beside a turned slide")
        var wide = Find.named(turned, "paper")
        Find.same(wide.height, 540, "height of a turned slide")
        Find.same(wide.x, 200, "black beside a turned slide")
        Find.same(Find.named(plain, "notes").visible, false, "notes of a slide without any")
        var middle = Find.named(plain, "paper")
        Find.same(Math.abs(2 * middle.y + middle.height - 960) <= 1, true, "slide without notes is in the middle")
    }

    Document {
        id: file

        path: root.path
        layoutWidth: 400
    }
    Loader {
        id: shown
    }
    Loader {
        id: opened

        Component.onCompleted: setSource("../../qml/pages/DocumentPage.qml", {
            width: 540, height: 960, path: root.path, fileName: "notes.pptx"
        })
    }
    SlideWithNotes {
        id: upright

        width: 540
        height: 960
        document: file
        slide: 1
        upright: true
    }
    SlideWithNotes {
        id: squat

        width: 540
        height: 400
        document: file
        slide: 1
        upright: true
    }
    SlideWithNotes {
        id: turned

        width: 1360
        height: 540
        document: file
        slide: 1
    }
    SlideWithNotes {
        id: plain

        width: 540
        height: 960
        document: file
        slide: 0
        upright: true
    }
    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: {
            if (file.status !== "ready" || !opened.item || !opened.item.ready)
                return
            checkBodies()
            checkList(Find.named(opened.item, "body").item)
            checkPage(shown.item)
            root.reachedEnd = true
        }
    }
}
