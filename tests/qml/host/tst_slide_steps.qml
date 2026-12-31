// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

QtObject {
    id: root

    property bool reachedEnd
    property int asked
    readonly property var acts: [
        function() {
            same(deck.slide.held, false, "slide held before a touch")
            deck.touchedPage = 1
            deck.holdWord(85, 200)
        },
        function() {
            same(deck.selectedText(), "Built", "held word")
            same(deck.slide.held + " " + deck.slide.page + " " + deck.slide.hidden, "true 1 false", "held slide")
            same(Math.round(deck.slide.frame.x) + " " + Math.round(deck.slide.frame.width), "65 792", "frame of the text")
            same(deck.slide.background, "", "background of its own")
            deck.changeSlide("background", "#ffcc00")
        },
        function() {
            same(deck.slide.background, "#ffcc00", "background once set")
            deck.changeSlide("somersault", "")
            deck.changeSlide("move", "elsewhere")
            same(deck.lastStep, asked, "steps sent for words nobody knows")
            deck.changeSlide("hide", "")
        },
        function() {
            same(deck.isHidden(1) + " " + deck.slide.hidden, "true true", "slide hidden")
            deck.changeSlide("move", "3")
        },
        function() {
            same(deck.slide.page + " " + deck.isHidden(3) + " " + deck.isHidden(1), "3 true true", "slide moved")
            same(deck.pageName(3), "The outer jetty", "name of the moved slide")
            deck.changeSlide("duplicate", "")
        },
        function() {
            same(deck.pageCount + " " + deck.slide.page, "6 4", "slide copied")
            deck.changeSlide("delete", "")
        },
        function() {
            same(deck.pageCount + " " + deck.slide.held, "5 false", "slide deleted")
            deck.touchedPage = 0
            deck.holdWord(930, 20)
        },
        function() {
            same(deck.slide.held + " " + deck.slide.frame, "true undefined", "slide held beside its text")
            deck.changeSlide("new", "")
        },
        function() {
            same(deck.pageCount + " " + deck.slide.page + " " + !!deck.slide.frame, "6 1 true", "new slide")
            same(deck.slide.blanks.length + " " + deck.slide.blanks[0].kind, "1 text", "empty boxes on the new slide")
            same(deck.slide.blanks[0].area.width > 100, true, "width of the empty box")
            deck.changeSlide("leave", "")
        },
        function() {
            same(deck.slide.held + " " + deck.slide.blanks.length, "false 0", "slide left")
            reachedEnd = true
        }
    ]

    property Document deck: Document {
        path: Qt.resolvedUrl("../../documents/notes.pptx").toString().replace("file://", "")
        layoutWidth: 400
        onStatusChanged: if (status === "ready" && root.asked === 0) root.next()
        onAnswered: {
            root.same(problem, "", "answer to step " + step)
            root.next()
        }
    }

    function next() {
        var act = acts[asked]
        act()
        asked += 1
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }
}
