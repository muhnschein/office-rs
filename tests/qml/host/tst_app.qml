// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import OfficeRs 1.0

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
        reachedEnd = true
    }
}
