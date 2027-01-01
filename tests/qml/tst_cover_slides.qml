// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

CoverBench {
    steps: [
        function() {
            open("talk.pptx")
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(lines(), "talk|", "lines for slides")
            Find.same(papers().map(function(paper) { return paper.page }).join(), "0,1", "slides on the cover")
            Find.same(papers()[1].y >= papers()[0].y + papers()[0].fullHeight, true, "second slide below the first")
            leave(1, 0, 0)
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(paper().page, 1, "slide on the cover")
            cover.live = false
            pageStack.push(Qt.resolvedUrl("../../qml/document/SizePage.qml"), { current: "2" }, PageStackAction.Immediate)
            return true
        },
        function() {
            if (page.choices === undefined && page.current === undefined)
                return false
            cover.live = true
            if (!Find.named(cover, "coverDocument").item || paper().revision === 0)
                return false
            Find.same(paper().page, 1, "slide on the cover under a list of sizes")
            cover.live = false
            pageStack.pop(undefined, PageStackAction.Immediate)
            return true
        },
        function() {
            if (!page.view)
                return false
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
            Find.same(papers().map(function(paper) { return paper.page }).join(), "2", "slides on the cover behind the full screen")
            cover.live = false
            open("notes.pptx")
            return true
        },
        function() {
            if (!page.view)
                return false
            page.view.show(1)
            return true
        },
        function() {
            if (page.slides === undefined)
                return false
            cover.live = true
            if (!Find.named(cover, "coverDocument").item || paper().revision === 0)
                return false
            Find.same(papers().map(function(paper) { return paper.page }).join(), "1,3", "a hidden slide stays off the cover during a show")
            close()
            return true
        },
        function() {
            if (Find.named(cover, "coverDocument").item)
                return false
            Find.same(Find.named(cover, "coverHome").visible, true, "kingfisher after a show was closed")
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
}
