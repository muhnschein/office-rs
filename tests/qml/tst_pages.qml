// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/document"
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd

    AboutPage { id: about }
    DocumentPage { id: document }
    LossDialog { id: losses }
    Saving { id: saving }
    MorePage {
        id: more

        property string question
        property string given

        visible: true
        document: QtObject { property bool selecting; property var look: ({ highlight: "#ffff00", table: true, align: "right" }) }
        alignments: [{ id: "left", name: "Left" }, { id: "right", name: "Right" }]
        onAsked: question = name
        onChosen: given = name + " " + value
        onSearched: given = "searched"
        onShared: given = "shared"
    }
    SizePage {
        id: sizes

        property string given

        current: "10.5"
        onChosen: given = size
    }
    ChoicePage {
        id: styles

        width: 540
        height: 960
        visible: true
        choices: [
            { id: "Normal", name: "Normal", look: { font: "Cambria", size: 10, bold: false, italic: false } },
            { id: "Title", name: "Title", look: { font: "Calibri", size: 26, bold: true, italic: false } },
            { id: "Quote", name: "Quote", look: { font: "Cambria", size: 9, bold: false, italic: true } },
            { id: "3", name: "Third slide" }
        ]
    }
    ChoicePage {
        id: places

        width: 540
        height: 960
        visible: true
        current: "1"
        choices: [
            { id: "0", number: "1", name: "Spring" },
            { id: "1", number: "2", name: "What we found below the waterline of the eastern jetty and what it means for everybody who keeps a boat there" },
            { id: "2", number: "3", name: "Spring" }
        ]
    }
    FontPage {
        id: fonts

        current: "Aptos"
    }
    ColorPage {
        id: colors

        property string given: "nothing"

        none: "None"
        colors: ["#ffff00", "#00ff00"]
        onChosen: given = color
    }

    function checkMore() {
        var highlight = Find.named(more, "highlight")
        Find.same(Find.named(highlight, "value").text, "", "word beside a highlight colour")
        Find.same(String(Find.named(highlight, "swatch").color), "#ffff00", "shown highlight colour")
        Find.same(Find.named(more, "align").value, "Right", "shown alignment")
        highlight.clicked(null)
        Find.same(more.question, "highlight", "page asked for")
        var given = ["clear", "above", "below", "delete"].map(function(name) {
            var row = Find.named(more, name)
            Find.same(row.visible, true, name + " in a table")
            row.clicked(null)
            return more.given
        })
        Find.named(more, "align").menu._contentColumn.children[0].clicked()
        Find.same(more.given, "align left", "picked alignment")
        Find.same(given.join(","), "clear ,row above,row below,row delete", "what the rows do")
        more.document.look = { highlight: "", table: false }
        Find.same(Find.named(highlight, "value").text, "None", "word for no highlight")
        Find.same(Find.named(more, "delete").visible, false, "rows of a table outside a table")
        Find.same(Find.named(more, "searchHeld").visible || Find.named(more, "shareHeld").visible, false, "search and share without held words")
        more.document.selecting = true
        var words = ["searchHeld", "shareHeld"].map(function(name) {
            var row = Find.named(more, name)
            Find.same(row.visible, true, name + " with held words")
            row.clicked(null)
            return more.given
        })
        Find.same(words.join(), "searched,shared", "what the rows for held words do")
    }

    function checkPlaces() {
        var list = Find.named(places, "choices")
        list.forceLayout()
        var rows = [0, 1, 2].map(function(place) {
            list.currentIndex = place
            return list.currentItem
        })
        var title = Find.named(rows[1], "name")
        Find.same(title.lineCount > 1 && !title.truncated, true, "long title in several lines")
        Find.same(rows[1].height >= title.height + 2 * Theme.paddingMedium, true, "row as high as its title")
        Find.same(rows[0].height, Theme.itemSizeSmall, "row with a short title")
        Find.same(rows[2].y, rows[1].y + rows[1].height, "next row below the long title")
        Find.same(rows.map(function(row) { return row.current }).join(), "false,true,false", "place of the slide among equal titles")
        Find.same(rows.map(function(row) { return Find.named(row, "number").text }).join(), "1,2,3", "numbers of the slides")
    }

    function checkSizes() {
        var sizesRead = ["1", "10,5", "10.5", "11.", "1638", "0.5", "1638.5", "10.25", "", ".", "-3"].map(sizes.size)
        Find.same(sizesRead.join(" "), "1 10.5 10.5 11 1638      ", "sizes read from the field")
    }

    function checkStyles() {
        var list = Find.named(styles, "choices")
        var looks = styles.choices.map(function(choice, place) {
            list.currentIndex = place
            var font = list.currentItem.font
            return [font.family, font.pixelSize, font.bold, font.italic].join(" ")
        })
        var quote = Math.max(Theme.fontSizeSmall, Math.round(Theme.fontSizeMedium * 0.9))
        Find.same(looks.join(), ["Cambria " + Theme.fontSizeMedium + " false false", "Calibri " + Theme.fontSizeExtraLarge + " true false",
            "Cambria " + quote + " false true", Theme.fontFamily + " " + Theme.fontSizeMedium + " false false"].join(), "looks of the names")
    }

    function checkFonts() {
        fonts.fill(["Sail Sans Pro", "Arial"])
        var list = Find.named(fonts, "choices")
        var names = []
        for (var i = 0; i < list.count; ++i) {
            var font = list.model.get(i)
            names.push([font.name, font.place, font.missing].join(" "))
        }
        Find.same(names.join(", "), "Aptos document true, Arial others false, Calibri others true, Cambria others true, "
            + "Courier New others true, Sail Sans Pro others false, Times New Roman others true", "fonts in the list")
    }

    function checkColors() {
        var picker = Find.named(colors, "colors")
        Find.same(picker.colors.length, 2, "colours to pick from")
        picker.colorClicked("#00ff00")
        Find.same(colors.given, "#00ff00", "picked colour")
        Find.named(colors, "none").clicked(null)
        Find.same(colors.given, "", "picked no colour")
    }

    function checkWords() {
        Find.same(Find.named(about, "appVersion").text, "Alcedo " + App.version, "version line")
        var expected = {
            "unknown": "This is not a document Alcedo knows",
            "not-yet": "Presentations from LibreOffice can't be opened yet",
            "empty": "This file is empty",
            "too-old": "This file is from an Office version older than 1997",
            "missing": "This file is gone",
            "card-out": "This file is on a memory card that isn't inserted",
            "unreadable": "This file can't be read",
            "out-of-reach": "Alcedo isn't allowed to open files in this folder",
            "too-large": "This file is too large for this phone",
            "locked": "Documents with a password can't be opened yet",
            "memory": "This document needs more memory than this phone has",
            "damaged": "This document can't be opened"
        }
        for (var name in expected) {
            Find.same(document.problem(name), expected[name], "text for " + name)
            Find.same(document.hint(name).length > 0, true, "hint for " + name)
        }
        Find.same(document.hint("locked"), "Save it without a password to open it here", "hint for a locked document")
        Find.same(document.hint("out-of-reach"), "Move the file to Documents, Downloads or a memory card", "hint for a file out of reach")
        Find.same(document.hint("memory"), "Close Alcedo before you open another document", "hint for memory")
        var kinds = ["text", "cells", "pictures", "drawings", "charts", "diagrams", "embedded", "macros", "controls",
            "media", "comments", "tracked-changes", "notes", "fields", "equations", "content-controls", "links",
            "bookmarks", "animations", "transitions", "format-rules", "validations", "names", "pivot-tables",
            "signatures", "properties"]
        var told = {}
        kinds.forEach(function(kind) {
            var words = losses.words(kind, 2)
            Find.same(words.indexOf("2 "), 0, "number of lost " + kind)
            Find.same(told[words], undefined, "same words for another kind as for " + kind)
            told[words] = kind
        })
        Find.same(losses.words("pictures", 1), "1 picture", "one lost picture")
        Find.same(losses.words("formatting", 1), "Some formatting", "lost formatting")
        Find.same(losses.words("unknown", 1), "Possibly some formatting, pictures or notes", "loss of unknown kind")
        Find.same(saving.words("read-only"), "Not saved: this file or its folder can't be changed", "read-only file")
        Find.same(saving.words("full"), "Not saved: no space left", "full storage")
        Find.same(saving.words("unwritable"), "Not saved: the file can't be written", "file that can't be written")
        Find.same(saving.words("memory"), "Not saved: this document is too large to be saved on this phone", "document too large to be saved")
        Find.same(saving.words("refused"), "Not saved: something went wrong", "refused save")
    }

    Timer {
        interval: 0
        running: true
        onTriggered: {
            checkMore()
            checkSizes()
            checkStyles()
            checkPlaces()
        checkFonts()
            checkColors()
            checkWords()
            root.reachedEnd = true
        }
    }
}
