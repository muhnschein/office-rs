// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/pages"
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int stage
    property var stages: []
    property int finished
    property string fileName: "signed.xlsx"
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property Item current: pageStack.currentPage
    readonly property bool settled: !!current && !pageStack.busy && current.status === PageStatus.Active
    property Item home

    function sheet() {
        var body = current.ready ? Find.named(current, "body").item : null
        return body && body.document && !body.document.working ? body : null
    }

    function settle() {
        var saving = Find.named(current, "saving")
        saving.outcome = { problem: "", lost: [] }
        saving.settle()
    }

    function countFinished() {
        Find.named(current, "saving").finished.connect(function() { ++window.finished })
    }

    function rent(body) {
        return body.document.place(0, 0, 0, 150, 45).input
    }

    function typeInto(body, name, text) {
        var field = Find.named(body, "field")
        body.type(name)
        field.put(text, text.length)
        Find.same(body.pending + " " + current.unsaved, "true true", "value still to be taken counts as unsaved")
    }

    function leaveFormula() {
        if (current.accept === undefined)
            return false
        current.accept()
        return true
    }

    function openSheet() {
        home = home || current
        if (current !== home)
            return false
        Find.same(home.document, null, "document left behind on the first page")
        home.openOnceActive(folder + fileName, fileName)
        return true
    }

    function leaveWithoutDraft(body) {
        Find.missDrafts(body.document)
        pageStack.navigateBack()
    }

    function change(input) {
        var body = sheet()
        body.document.changeCell(0, "B3", input)
    }

    function picturesOf(name) {
        var pictures = Recent.latest.fileName === name ? [Recent.latest.picture] : []
        for (var i = 0; i < files.count; ++i) {
            if (files.itemAt(i).file.fileName === name)
                pictures.push(files.itemAt(i).file.picture)
        }
        return pictures.join()
    }

    function backHome() {
        return current === home && !home.document
    }

    initialPage: Component { HomePage { } }

    Repeater {
        id: files

        model: Recent

        Item {
            readonly property var file: model
        }
    }
    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (window.settled && window.stages[window.stage]())
                ++window.stage
        }
    }
}
