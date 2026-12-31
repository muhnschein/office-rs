// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int step
    property var home
    readonly property Item current: pageStack.currentPage
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    property var openTwo: [
        function() {
            home = current
            home.openOnceActive(folder + "clock.xlsx", "clock.xlsx")
            return true
        },
        function() { return change() },
        function() { return openNext("budget.xlsx") },
        function() { return change() }
    ]
    property var steps: []

    function change() {
        var sheet = body()
        if (!sheet)
            return false
        if (!sheet.document.unsaved) {
            sheet.document.changeCell(0, "A1", "7")
            return false
        }
        pageStack.navigateBack()
        return true
    }

    function openNext(name) {
        if (!isHome() || home.document)
            return false
        home.openOnceActive(folder + name, name)
        return true
    }

    function isHome() {
        return current === home
    }

    function body() {
        var loader = Find.named(current, "body")
        return loader && loader.item && !loader.item.document.working ? loader.item : null
    }

    function queue() {
        return Find.named(home, "saveQueue")
    }

    function grid() {
        return Find.named(home, "recent")
    }

    function latest() {
        return Find.named(home, "latest")
    }

    function unsaved() {
        return Find.named(home, "unsaved")
    }

    function tile(at) {
        return Find.named(home, "tiles").children[at]
    }

    function drag() {
        return Find.named(home, "drag")
    }

    function touch() {
        return Find.named(home, "unsavedTouch")
    }

    function tap(item) {
        var at = item.mapToItem(touch(), 5, 5)
        touch().press(at.x, at.y)
        touch().tap(at.x, at.y)
    }

    function hold(item) {
        var at = item.mapToItem(touch(), 5, 5)
        touch().press(at.x, at.y)
        touch().hold(at.x, at.y)
    }

    function dragTo(item) {
        var place = item.mapToItem(latest(), item.width / 2, item.height / 2)
        drag().move(latest(), place.x, place.y)
    }

    function acts() {
        return Find.named(home, "more").visible
    }

    function shares() {
        return Find.named(home, "share").visible
    }

    function names() {
        return Recent.unsaved.map(function(file) { return file.fileName }).join(" ")
    }

    function text(item, name) {
        var label = Find.named(item, name)
        return label.whole || label.text
    }

    function remorse() {
        for (var i = 0; i < home.children.length; ++i) {
            if (home.children[i].trigger && home.children[i].active)
                return home.children[i]
        }
        return null
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/HomePage.qml")

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (window.current && !pageStack.busy && window.steps[window.step]())
                ++window.step
        }
    }
}
