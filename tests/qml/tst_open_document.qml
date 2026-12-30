// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property bool pickerSeen
    readonly property Item current: pageStack.currentPage

    function step() {
        if (!current || pageStack.busy)
            return
        if (current.fileName !== undefined) {
            Find.same(pickerSeen, true, "picker shown before the document")
            Find.same(current.fileName, "budget.xlsx", "file on the document page")
            Find.same(current.path, "/x/budget.xlsx", "path on the document page")
            Find.same(pageStack.depth, 2, "pages on the stack")
            reachedEnd = true
        } else if (current.selectedContentProperties !== undefined || current.nameFilters !== undefined) {
            pickerSeen = true
            Find.same(current.nameFilters.join(" "), "*.docx *.odt *.doc *.rtf *.txt *.xlsx *.ods *.xls *.csv *.pptx *.ppt *.odp", "picker's file filter")
            current._handleSelectionProperties({ fileName: "budget.xlsx", filePath: "/x/budget.xlsx", url: "file:///x/budget.xlsx" })
        } else if (!pickerSeen) {
            Find.named(current, "openDocument").clicked()
        }
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/HomePage.qml")

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: window.step()
    }
}
