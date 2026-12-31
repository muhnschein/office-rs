// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/cover"
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property Item page: pageStack.currentPage
    property alias cover: coverPage
    property var steps: []

    function close() {
        var first = pageStack.find(function(page) { return page.objectName === "first" })
        if (page !== first)
            pageStack.pop(first, PageStackAction.Immediate)
    }

    function open(name) {
        close()
        pageStack.push(Qt.resolvedUrl("../../qml/pages/DocumentPage.qml"), { path: folder + name, fileName: name }, PageStackAction.Immediate)
    }

    function leave(at, x, y) {
        cover.live = false
        page.view.moveTo(at, x, y)
        cover.live = true
    }

    function shown() {
        return page.ready && page.view && Find.named(cover, "coverDocument").item && paper().revision > 0
    }

    function papers() {
        return Find.all(cover, "coverPaper")
    }

    function paper() {
        return papers()[0]
    }

    function lines() {
        return ["coverTitle", "coverUnsaved"].map(function(name) { return Find.named(cover, name).text }).join("|")
    }

    initialPage: Component { Page { objectName: "first" } }

    CoverPage {
        id: coverPage

        width: 198
        height: 300
        live: true
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (!pageStack.busy && window.page && window.steps[0]())
                window.steps.shift()
            window.reachedEnd = window.steps.length === 0
        }
    }
}
