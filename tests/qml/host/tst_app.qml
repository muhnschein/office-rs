// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Kirjo 1.0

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
        same(App.kindOf("photo.jpg"), "", "kind of a photo")
        same(App.fileFilters.join(" "), "*.docx *.xlsx *.pptx", "file filter")
        same(App.localPath("file:///x/My%20letter%C3%A4%23.docx"), "/x/My letterä#.docx", "path of a file address")
        same(App.localPath("/x/50%25 #1.docx"), "/x/50%25 #1.docx", "path given without an address")
        same(App.localPath("https://example.org/a.docx"), "", "path of a web address")
        same(App.reaches("/run/media/user/card/a.docx"), true, "reach of a memory card")
        same(App.reaches("/home/someone/Documents/a.docx"), true, "reach of Documents")
        same(App.reaches("/home/someone/Music/a.docx"), false, "reach of Music")
        reachedEnd = true
    }
}
