// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

QtObject {
    property bool reachedEnd

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }

    Component.onCompleted: {
        same(App.kindOf("letter.docx"), "text", "kind of a docx")
        same(App.kindOf("budget.xlsx"), "sheet", "kind of an xlsx")
        same(App.kindOf("talk.pptx"), "slides", "kind of a pptx")
        same(App.kindOf("notes.odt"), "text", "kind of an odt")
        same(App.kindOf("talk.odp"), "", "kind of an odp")
        same(App.kindOf("photo.jpg"), "", "kind of a photo")
        same(App.fileFilters.join(" "), "*.docx *.odt *.doc *.rtf *.txt *.xlsx *.ods *.xls *.csv *.pptx *.ppt *.odp", "file filter")
        same(App.localPath("file:///x/My%20letter%C3%A4%23.docx"), "/x/My letterä#.docx", "path of a file address")
        same(App.localPath("/x/50%25 #1.docx"), "/x/50%25 #1.docx", "path given without an address")
        same(App.localPath("https://example.org/a.docx"), "", "path of a web address")
        same(App.reaches("/run/media/user/card/a.docx"), true, "reach of a memory card")
        same(App.reaches("/home/someone/Documents/a.docx"), true, "reach of Documents")
        same(App.reaches("/home/someone/Music/a.docx"), false, "reach of Music")

        same(/^\S.*\d/.test(App.osName()), true, "the system's name and version")

        var notices = Qt.resolvedUrl("notices.txt")
        var parts = App.parts(notices)
        same(parts.length, 2, "number of parts")
        same([parts[0].name, parts[0].version, parts[0].licence, parts[0].source].join("; "),
             "atom; 1.2.0; MIT OR Apache-2.0; https://example.org/atom", "first part")
        same(parts[1].source, "", "source of a part without an address")
        same(App.partText(notices, 0).join("|"), "Second text.|First text.", "text of the first part")
        same(App.partText(notices, -1).length, 0, "text of no part")
        same(App.parts(Qt.resolvedUrl("missing.txt")).length, 0, "parts in a missing file")
        reachedEnd = true
    }
}
