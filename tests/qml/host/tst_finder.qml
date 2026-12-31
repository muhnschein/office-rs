// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

QtObject {
    id: root

    property bool reachedEnd
    property bool opened
    property int chosen
    property int at: -1
    property int oldRevision
    property var firstArea: ({})
    property real below
    readonly property string folder: Qt.resolvedUrl("../../documents/").toString().replace("file://", "")
    readonly property var steps: [
        { act: function() { search("crossbeams") }, check: firstHit },
        { act: function() { finder.step(1) }, check: nextHit },
        { act: function() { finder.step(-2) }, check: lastHit },
        { act: searchFromFirst, check: function() { same(finder.at, 2, "first hit below the first") } },
        { act: function() { finder.step(1) }, check: function() { same(chosen, 5, "hits chosen") } },
        { act: wrap, until: function() { return finder.revision !== oldRevision }, check: wrapped },
        { act: function() { search("crossbeams") }, check: goesOnFromElsewhere },
        { act: function() { finder.goOnFrom(0, 0, 1e6); search("crossbeams") }, check: startsAnew },
        { act: function() { finder.search("COSTS", true, false, 0, 0, 0) }, check: nothing },
        { act: function() { finder.search("costs", false, true, 0, 0, 0) }, check: function() { same(finder.count > 1, true, "whole words") } },
        { act: function() { finder.search("cost", false, true, 0, 0, 0) }, check: nothing },
        { act: function() { search("Both prices") }, check: inNote },
        { act: function() { search("crossbeams"); search("yearly report") }, check: function() { same(finder.count, 1, "hits of the last word") } },
        { act: function() { search("  ") }, check: nothing },
        { act: function() { search("larch"); finder.end() }, check: ended },
        { act: function() { guide.layoutWidth = 400 }, until: function() { return finder.revision !== oldRevision }, check: ended }
    ]
    property Timer soon: Timer {
        interval: 0
        onTriggered: root.advance()
    }
    property HitMarks marks: HitMarks {
        finder: root.finder.number
        changes: root.finder.changes
        zoom: 1
    }
    property Finder lonely: Finder { }
    property Document guide: Document {
        path: root.folder + "guide.docx"
        layoutWidth: 400
        onStatusChanged: if (status === "ready") root.begin()
        onRevisionChanged: root.soon.restart()
    }
    property Finder finder: Finder {
        document: guide.number
        revision: guide.revision
        onChosen: ++root.chosen
        onChanged: root.soon.restart()
    }

    function begin() {
        if (opened)
            return
        opened = true
        lonely.search("larch", false, false, 0, 0, 0)
        same([lonely.count, lonely.searching, lonely.at].join(), "0,false,0", "search without a document")
        lonely.step(1)
        same(lonely.at, 0, "step without a hit")
        at = 0
        steps[0].act()
        same([finder.active, finder.searching, finder.count].join(), "true,true,0", "before the answer")
    }

    function advance() {
        if (at < 0 || at >= steps.length || finder.searching || steps[at].until && !steps[at].until())
            return
        steps[at].check()
        ++at
        if (at < steps.length)
            steps[at].act()
        else
            reachedEnd = true
    }

    function search(word) {
        finder.search(word, false, false, 0, 0, 0)
    }

    function firstHit() {
        same(finder.count > 5, true, "several hits")
        same([finder.at, finder.more, finder.fresh, chosen].join(), "1,false,true,1", "first hit")
        same([finder.hit.page, finder.hit.inNote, finder.hit.areas.length].join(), "0,false,1", "place of the first hit")
        firstArea = finder.hit.areas[0]
        same(marksWithin(0, 1e6), finder.count - 1, "other hits")
        same(marksWithin(0, 1), 0, "hits above all")
        same(marksWithin(1, 1e6), 0, "hits on another page")
        marksMove()
        same(finder.noteTexts().length, 0, "note of a hit in the text")
    }

    function marksMove() {
        marksWithin(0, 1e6)
        var before = marks.places()[0]
        marks.zoom = 2
        same(before.y > 0 && marks.places()[0].y === 2 * before.y, true, "mark in a page twice as large")
        marks.zoom = 1
        marks.gapHeight = 30
        same(marks.places()[0].y, before.y + 30, "mark below an open gap")
        marks.gapAt = before.y + 1
        same(marks.places()[0].y, before.y, "mark above an open gap")
        marks.gapHeight = 0
        marks.color = "#ff0000"
        same([marks.changes, marks.color].join(), finder.changes + ",#ff0000", "changes and colour of the marks")
    }

    function marksWithin(page, height) {
        marks.page = page
        marks.within = Qt.rect(0, 0, 1e6, height)
        return marks.places().length
    }

    function nextHit() {
        same(finder.at, 2, "second hit")
        same(finder.hit.areas[0].y > firstArea.y, true, "second hit is below")
    }

    function lastHit() {
        same(finder.at, finder.count, "hit before the first")
    }

    function searchFromFirst() {
        finder.search("crossbeams", false, false, 0, 0, firstArea.y + firstArea.height)
    }

    function wrap() {
        below = finder.hit.areas[0].y
        oldRevision = guide.revision
        guide.layoutWidth = 200
    }

    function wrapped() {
        same([finder.at, finder.fresh].join(), "3,true", "hit after the text was wrapped anew")
        same(finder.hit.areas[0].y > below, true, "hit moved down")
        same(chosen, 5, "hits chosen after the text was wrapped anew")
        oldRevision = guide.revision
    }

    function goesOnFromElsewhere() {
        var first = finder.hit.areas[0]
        finder.step(-1)
        finder.goOnFrom(0, 0, first.y + first.height)
        same(finder.at, finder.count, "hit before the next step")
        finder.step(1)
        same(finder.at, 2, "next hit from another place")
        finder.step(1)
        same(finder.at, 3, "hit after that")
        finder.goOnFrom(0, 0, first.y + first.height)
        finder.step(-1)
        same(finder.at, 1, "hit before another place")
    }

    function startsAnew() {
        same(finder.at, 1, "first hit of a new search")
        finder.step(1)
        same(finder.at, 2, "second hit of a new search")
    }

    function nothing() {
        same([finder.at, finder.count, finder.active].join(), "0,0,true", "nothing found")
        same(finder.hit.areas, undefined, "place of nothing")
    }

    function inNote() {
        same([finder.count, finder.hit.inNote, finder.hit.paragraph].join(), "1,true,0", "hit in a note")
        same(finder.hit.share > 0.3 && finder.hit.share < 0.8, true, "way into the note")
        var texts = finder.noteTexts()
        same(texts.length, 2, "paragraphs of the note")
        same(texts[0].indexOf("<span class=\"here\">Both prices</span>") > 0, true, "marked words")
        same(guide.target(1, finder.hit.areas[0].x + 1, finder.hit.areas[0].y + 1, 2).label, "1", "note at the hit")
    }

    function ended() {
        same([finder.active, finder.searching, finder.count, finder.at].join(), "false,false,0,0", "search closed")
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }
}
