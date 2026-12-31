// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

CoverBench {
    steps: [
        function() {
            Find.same(Find.named(cover, "coverHome").visible, true, "kingfisher with nothing open")
            var bird = Find.named(cover, "coverBird")
            var name = Find.named(cover, "coverName")
            Find.same(bird.status, Image.Ready, "kingfisher is drawn")
            var sizes = [[470, 752], [300, 480], [198, 300], [126, 200]]
            sizes.forEach(function(size) {
                cover.width = size[0]
                cover.height = size[1]
                var at = " on a cover of " + size.join(" x ")
                Find.same(bird.y - name.y - name.height >= Theme.paddingLarge, true, "room between name and kingfisher" + at)
                Find.same(bird.x === 0 && bird.width === cover.width, true, "kingfisher as wide as the cover" + at)
                Find.same(bird.y + bird.height >= cover.height, true, "kingfisher down to the lower edge" + at)
            })
            cover.width = 470
            cover.height = 752
            Find.same(bird.y + bird.height, cover.height, "kingfisher pushed down on a large cover")
            cover.width = 198
            cover.height = 300
            Find.same(/alcedo\.svg$/.test(bird.source), true, "kingfisher for a dark ambience")
            Theme.setColorScheme(Theme.DarkOnLight)
            Find.same(/alcedo-light\.svg$/.test(bird.source), true, "kingfisher for a light ambience")
            Find.same(bird.status, Image.Ready, "kingfisher for a light ambience is drawn")
            Theme.setColorScheme(Theme.LightOnDark)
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
            var last = Find.named(cover, "coverNumber")
            Find.same(last.mapToItem(cover, 0, last.height).y <= cover.height, true, "last of three lines inside the cover")
            Find.same(paper().height > cover.height / 2, true, "page fills more than half of the cover")
            Find.same(paper().viewY, paper().fullHeight - paper().height, "end of a text")
            page.document.paste(new Array(200).join("Beans\n"))
            return true
        },
        function() {
            var pages = page.document.printedPages
            if (!page.document.unsaved || pages === 0 || pages === 4)
                return false
            var at = page.view.position()
            var number = page.document.whereabouts(at.page, at.x, at.y).printed + 1
            Find.same(lines(), "letter|Page " + number + " of " + pages + "|Not saved yet", "lines for a changed text, its pages counted again")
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
            Find.same(lines(), "budget|Budget|", "lines for a sheet")
            leave(1, 0, 0)
            return true
        },
        function() {
            if (!shown())
                return false
            Find.same(lines(), "budget|Rows|", "lines for the second sheet")
            page.document.changeCell(1, "A1", "7")
            return true
        },
        function() {
            if (!page.document.unsaved || page.document.working)
                return false
            Find.same(lines(), "budget|Rows|Not saved yet", "lines for a changed sheet")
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
            Find.same(lines(), "clock||", "lines for the only sheet")
            cover.live = false
            Find.same(Find.named(cover, "coverDocument").item, null, "page kept on a cover that went out of sight")
            cover.live = true
            return true
        }
    ]
}
