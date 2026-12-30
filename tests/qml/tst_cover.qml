// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../../qml/cover"
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property Item page: pageStack.currentPage
    property var steps: [
        function() {
            Find.same(Find.named(cover, "coverHome").visible, true, "kingfisher with nothing open")
            open("letter.docx")
            return true
        },
        function() {
            if (!shown() || page.document.printedPages === 0)
                return false
            Find.same(Find.named(cover, "coverHome").visible, false, "kingfisher behind a document")
            Find.same(lines(), "letter||Page 1 of " + page.document.printedPages, "lines for a text")
            Find.same(Math.round(paper().fullWidth), cover.width, "width of a text")
            Find.same(paper().viewY, 0, "start of a text")
            page.document.layoutWidth = 300
            return true
        },
        function() {
            var wide = page.document.pageWidth(0)
            if (wide < 299)
                return false
            Find.same(Math.abs(paper().zoom - cover.width / wide) < 0.001, true, "scale after a new layout")
            leave(0, 0, 100000)
            return true
        },
        function() {
            if (!shown())
                return false
            var pages = page.document.printedPages
            Find.same(pages > 1, true, "more than one page")
            Find.same(lines(), "letter|What to sow|Page " + pages + " of " + pages, "lines at the end of a text")
            Find.same(paper().viewY, paper().fullHeight - paper().height, "end of a text")
            open("budget.xlsx")
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(lines(), "budget|Budget|", "lines for a sheet")
            leave(1, 0, 0)
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(lines(), "budget|Rows|", "lines for the second sheet")
            open("clock.xlsx")
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(lines(), "clock||", "lines for the only sheet")
            cover.live = false
            Find.same(Find.named(cover, "coverDocument").item, null, "page kept on a cover that went out of sight")
            cover.live = true
            open("talk.pptx")
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(lines(), "talk||Slide 1 of 3", "lines for slides")
            leave(1, 0, 0)
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(lines(), "talk||Slide 2 of 3", "lines for the second slide")
            Find.same(paper().page, 1, "slide on the cover")
            cover.live = false
            page.view.show(2)
            return true
        },
        function() {
            if (page.slides === undefined)
                return false
            cover.live = true
            if (!Find.named(cover, "coverDocument").item || paper().revision === 0)
                return false
            Find.same(Find.named(cover, "coverHome").visible, false, "kingfisher behind a slide on the full screen")
            Find.same(lines(), "talk||Slide 3 of 3", "lines for a slide on the full screen")
            open("locked.docx")
            return true
        },
        function() {
            if (!page.failed)
                return false
            Find.same(Find.named(cover, "coverHome").visible, true, "kingfisher for a file that did not open")
            cover.live = false
            open("talk.pptx")
            return true
        },
        function() {
            if (!page.ready)
                return false
            Find.same(Find.named(cover, "coverDocument").item, null, "page drawn on a cover nobody sees")
            return true
        }
    ]

    function open(name) {
        pageStack.pop(null, PageStackAction.Immediate)
        pageStack.push(Qt.resolvedUrl("../../qml/pages/DocumentPage.qml"), { path: folder + name, fileName: name }, PageStackAction.Immediate)
    }

    function leave(at, x, y) {
        cover.live = false
        page.view.moveTo(at, x, y)
        cover.live = true
    }

    function shown() {
        return page.ready && page.view && Find.named(cover, "coverDocument").item && paper().revision > 0
    }

    function paper() {
        return Find.named(cover, "coverPaper")
    }

    function lines() {
        return ["coverTitle", "coverSection", "coverNumber"].map(function(name) { return Find.named(cover, name).text }).join("|")
    }

    initialPage: Component { Page { } }

    CoverPage {
        id: cover

        live: true
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (!pageStack.busy && window.page && window.steps[0]())
                window.steps.shift()
            window.reachedEnd = window.steps.length === 0
        }
    }
}
