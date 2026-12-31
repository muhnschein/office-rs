// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property string fileName
    property var window
    property var stages: []
    property int stage
    property bool drafts
    readonly property string folder: Qt.resolvedUrl("../documents/").toString()
    readonly property Item current: window ? window.pageStack.currentPage : null

    function body(name) {
        var body = current.fileName === name && current.ready ? Find.named(current, "body").item : null
        return body && !body.document.working ? body : null
    }

    function rent() {
        return body(fileName).document.place(0, 0, 0, 150, 45).input
    }

    function openSheet() {
        window.openFile(folder + fileName)
        return true
    }

    function change() {
        if (!body(fileName))
            return false
        if (!current.unsaved) {
            Find.same(rent() !== "" && rent() !== "4000", true, "a rent of its own before the change")
            if (!drafts)
                Find.missDrafts(body(fileName).document)
            body(fileName).document.changeCell(0, "B3", "4000")
            return false
        }
        return true
    }

    function openLetter() {
        window.openFile(folder + "letter.docx")
        return true
    }

    function isAsked() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Save changes?", "question before another file opens")
        return true
    }

    function cancel() {
        if (current.lost !== undefined)
            return false
        if (isAsked())
            current.reject()
        if (!body(fileName) || !current.shown)
            return false
        Find.same(rent() + " " + current.unsaved, "4000 true", "rent and unsaved after the other file was called off")
        Find.same(window.pageStack.previousPage().opening, undefined, "file still waiting after it was called off")
        return true
    }

    function letterOpens() {
        if (!body("letter.docx"))
            return false
        Find.same(window.pageStack.depth, 2, "pages below the letter")
        return true
    }

    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: {
            if (current && !window.pageStack.busy && current.status === PageStatus.Active && stages[stage]())
                ++stage
        }
    }

    Component.onCompleted: {
        var made = Qt.createComponent(Qt.resolvedUrl("../../qml/harbour-alcedo.qml"))
        window = made.createObject(root)
        if (!window)
            console.error("FAILED: " + made.errorString())
    }
}
