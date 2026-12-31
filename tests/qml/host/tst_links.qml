// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

QtObject {
    id: root

    property bool reachedEnd
    readonly property string folder: Qt.resolvedUrl("../../documents/").toString().replace("file://", "")
    readonly property string copyPath: folder + "Copy of guide.docx"
    property var found: ({})
    readonly property string nameInView: guide.headroom >= 0 && guide.status === "ready" ? guide.whereabouts(0, 0, 0).name : ""
    property Document budget: Document { }
    property Document guide: Document {
        path: root.folder + "guide.docx"
        layoutWidth: 400
        onStatusChanged: if (status === "ready") root.look()
    }

    function scan() {
        for (var y = 3; y < guide.pageHeight(0); y += 12) {
            for (var x = 4; x < guide.pageWidth(0); x += 8) {
                var one = guide.target(1, x, y, 3)
                var key = [one.kind, one.label || one.place || ""].join("")
                if (one.kind && !found[key + (one.named ? "-odd" : "")])
                    found[key + (one.named ? "-odd" : "")] = { is: one, at: guide.shownAt(1), above: guide.titleAbove(1) }
            }
        }
    }

    function look() {
        same(guide.target(1, 390, 10, 1).kind, undefined, "target on empty paper")
        same(guide.shownAt(1).length, 0, "marks on a place nobody named")
        same(guide.titleAbove(1), "", "heading above a place nobody named")
        scan()
        same(Object.keys(found).sort().join(" "), "hidden mail note1 note2 notei placeCosts placeGone placewhy unknown web web-odd", "targets")
        same(found["web"].is.host, "www.saha-virtanen.example", "site")
        same(found["web"].is.address, "https://www.saha-virtanen.example/larch?lang=en", "address")
        same(found["web-odd"].is.named, "www.saha-virtanen.example", "address in the words")
        same(found["mail"].is.to, "aino@lakeside-sailing.example", "who gets the mail")
        same(found["mail"].is.cc, "jonas@lakeside-sailing.example", "who gets a copy")
        same(found["mail"].is.bcc, "archive@lakeside-sailing.example", "who gets a hidden copy")
        same(found["mail"].is.subject, "East berths", "subject")
        same(found["hidden"].is.host, "larch-offers.example", "hidden site")
        same(found["hidden"].is.seems, "www.saha-virtanen.example", "site it looks like")
        same(found["unknown"].is.address, "file:///C:/Users/Jonas/prices.xlsx", "address of a file")
        same(found["note1"].is.paragraphs.length, 2, "paragraphs of a note")
        same(found["note1"].is.links.length, 1, "links in a note")
        same(found["note1"].is.links[0].host, "www.saha-virtanen.example", "site of a link in a note")
        same(found["note1"].at.length, 1, "marks on a note's number")
        same(found["note1"].above, "1 Why now", "heading above a note")
        lookAtTitles()
        Recent.changed.connect(lookAtCopy)
        guide.rememberIn(copyPath, 0, 0, 0)
    }

    function lookAtCopy() {
        if (reachedEnd || Recent.latest.path !== copyPath)
            return
        same(Recent.latest.place, guide.titles()[1].text, "heading remembered for a copy")
        reachedEnd = true
        Recent.forget([copyPath])
    }

    function lookAtTitles() {
        var titles = guide.titles()
        same(nameInView, "", "heading in view at the start")
        guide.headroom = titles[1].y
        same(nameInView, titles[1].text, "heading in view further down")
        same(titles.map(function(title) { return title.level + " " + title.text }).join("; "),
             "0 1 Why now; 1 1.1 What broke last autumn; 0 2 What we will do; 1 2.1 Lifting the old deck; "
             + "2 2.1.1 Brackets and screws; 0 3 Costs; 1 3.1 If prices rise", "headings")
        same(guide.bookmark(2, "Gone"), false, "bookmark that is not there")
        same(guide.shownAt(2).length, 0, "marks on a bookmark that is not there")
        same(guide.bookmark(2, "Costs"), true, "bookmark")
        same(Math.abs(guide.shownAt(2)[0].y - titles[5].y) < 10, true, "heading of the bookmark")
        same(budget.titles().length + budget.shownAt(1).length, 0, "headings without a document")
        same(budget.target(1, 1, 1, 1).kind, undefined, "target without a document")
        same(budget.bookmark(1, "Costs"), false, "bookmark without a document")
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }
}
