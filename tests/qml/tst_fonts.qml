// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import OfficeRs 1.0
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    readonly property var officeWidths: ({
        "Calibri": 188.56, "Cambria": 199.03, "Arial": 201.78, "Times New Roman": 185.81, "Courier New": 258
    })

    function lines() {
        var found = []
        for (var y = 0; y < document.pageHeight(0); ++y) {
            var place = document.place(0, 0, y, 1000, y)
            if (place.areas && (!found.length || found[found.length - 1].areas[0].y !== place.areas[0].y))
                found.push(place)
        }
        return found
    }

    function look() {
        var fonts = Object.keys(officeWidths)
        var found = lines()
        Find.same(found.length, fonts.length, "lines, one per font")
        for (var i = 0; i < fonts.length; ++i) {
            Find.same(found[i].text, "Hamburgefonstiv attention office 0123456789", "line in " + fonts[i])
            var width = found[i].areas[0].width
            var near = Math.abs(width - officeWidths[fonts[i]]) < 0.1
            Find.same(near ? officeWidths[fonts[i]] : width, officeWidths[fonts[i]], "width in " + fonts[i])
        }
        reachedEnd = true
    }

    Document {
        id: document

        path: Qt.resolvedUrl("../documents/fonts.docx").toString().replace("file://", "")
        layoutWidth: 1000
    }

    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: if (document.status === "ready") root.look()
    }
}
