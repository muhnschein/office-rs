// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

CoverBench {
    steps: [
        function() {
            Find.same(Find.named(cover, "coverHome").visible, true, "kingfisher with nothing open")
            open("letter.docx")
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(Find.named(cover, "coverHome").visible, false, "kingfisher behind a document")
            Find.same(lines(), "letter|", "lines for a text")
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
            Find.same(lines(), "letter|", "lines at the end of a text")
            var sign = Find.named(cover, "coverSign")
            Find.same(sign.name + sign.width, "text-large" + Theme.iconSizeMedium, "sign on the cover")
            var title = Find.named(cover, "coverTitle")
            Find.same(sign.mapToItem(cover, 0, sign.height).y <= title.mapToItem(cover, 0, 0).y, true, "sign above the name")
            Find.same(title.mapToItem(cover, 0, title.height).y <= cover.height, true, "name inside the cover")
            Find.same(paper().height > cover.height / 2, true, "page fills more than half of the cover")
            Find.same(paper().viewY, paper().fullHeight - paper().height, "end of a text")
            page.document.paste(new Array(200).join("Beans\n"))
            return true
        },
        function() {
            if (!page.document.unsaved)
                return false
            Find.same(lines(), "letter|Not saved yet", "lines for a changed text")
            var last = Find.named(cover, "coverUnsaved")
            Find.same(last.mapToItem(cover, 0, last.height).y <= cover.height, true, "last line inside the cover")
            page.document.undo()
            return true
        },
        function() {
            if (page.document.unsaved)
                return false
            open("budget.xlsx")
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(lines(), "budget|", "lines for a sheet")
            leave(1, 0, 0)
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(lines(), "budget|", "lines for the second sheet")
            page.document.changeCell(1, "A1", "7")
            return true
        },
        function() {
            if (!page.document.unsaved || page.document.working)
                return false
            Find.same(lines(), "budget|Not saved yet", "lines for a changed sheet")
            page.document.undo()
            return true
        },
        function() {
            if (page.document.unsaved)
                return false
            open("clock.xlsx")
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(lines(), "clock|", "lines for the only sheet")
            cover.live = false
            Find.same(Find.named(cover, "coverDocument").item, null, "page kept on a cover that went out of sight")
            cover.live = true
            return true
        }
    ]
}
