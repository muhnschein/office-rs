// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int step
    property var home
    readonly property Item current: pageStack.currentPage
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property var steps: [
        function() {
            home = current
            home.openOnceActive(folder + "clock.xlsx", "clock.xlsx")
            return true
        },
        function() { return change() },
        function() { return openNext("signed.xlsx") },
        function() { return change() },
        function() { return openNext("talk.pptx") },
        function() {
            if (!body())
                return false
            pageStack.navigateBack()
            return true
        },
        function() {
            if (!isHome() || Recent.latest.fileName !== "talk.pptx" || Recent.unsaved.length !== 2)
                return false
            Find.same(names(), "signed.xlsx clock.xlsx", "unsaved files below the latest")
            Find.same(unsaved().visible, true, "heading of the unsaved files")
            Find.same(Find.named(latest(), "unsavedLine").visible, false, "line under a saved file")
            Find.same(text(tile(1), "name"), "clock.xlsx", "name of the second unsaved file")
            Find.same(tile(0).mapToItem(home, 0, 0).x, grid().mapToItem(home, 0, 0).x, "left edge of the unsaved files")
            Find.same(tile(1).width + " " + tile(1).height, grid().cellWidth + " " + grid().cellHeight, "size of an unsaved file")
            home.clear()
            remorse().trigger()
            return true
        },
        function() {
            if (Recent.count !== 2)
                return false
            Find.same(Recent.latest.fileName + " " + names(), "signed.xlsx clock.xlsx", "files after clearing the list")
            Find.same(Find.named(latest(), "unsavedLine").visible, true, "line under an unsaved file")
            Find.same(Find.named(home, "clear").wanted, false, "menu entry to clear a list of unsaved files")
            home.openOnceActive(folder + "talk.pptx", "talk.pptx")
            return true
        },
        function() {
            if (!body())
                return false
            pageStack.navigateBack()
            return true
        },
        function() {
            if (!isHome() || Recent.unsaved.length !== 2)
                return false
            drag().begin(latest(), 0, 5, 5)
            Find.same(acts() + " " + shares(), "true true", "buttons for a saved file")
            dragTo(tile(1))
            Find.same(Recent.selectedCount + " " + Recent.selectedUnsaved, "3 2", "files after dragging over all")
            Find.same(acts() + " " + shares(), "false true", "buttons for saved and unsaved files")
            dragTo(tile(0))
            Find.same(Recent.selectedCount, 2, "files after dragging back")
            drag().letGo(latest())
            latest().clicked(null)
            Find.same(acts() + " " + shares(), "true true", "buttons for an unsaved file")
            home.share()
            return true
        },
        function() {
            if (current.accept === undefined)
                return false
            Find.same(current.title, "Share without the latest changes?", "question before sharing")
            Find.same(current.text.indexOf("%n of the selected file"), -1, "number in the question before sharing")
            current.reject()
            return true
        },
        function() {
            if (!isHome())
                return false
            Find.same(home.sharing, false, "shared after saying no")
            tile(1).clicked(null)
            home.showMore()
            return true
        },
        function() {
            if (!Find.named(current, "saveFiles"))
                return false
            Find.same(Find.named(current, "remove").visible, false, "removing unsaved files")
            Find.named(current, "discard").clicked(null)
            return true
        },
        function() {
            if (current.accept === undefined)
                return false
            Find.same(current.title + " " + current.acceptText, "Discard changes? Discard", "question before discarding")
            current.reject()
            return true
        },
        function() {
            if (!isHome())
                return false
            Find.same(Recent.unsaved.length + " " + Recent.selectedCount, "2 2", "files after keeping the changes")
            tile(1).clicked(null)
            home.showMore()
            return true
        },
        function() {
            if (!Find.named(current, "saveFiles"))
                return false
            Find.named(current, "saveFiles").clicked(null)
            return true
        },
        function() {
            if (current.lost === undefined)
                return false
            Find.same(current.fileName + " " + current.lost.length + " " + current.lost[0].kind, "signed.xlsx 1 signatures", "loss told after saving from the list")
            pageStack.navigateBack()
            return true
        },
        function() {
            if (!isHome() || Recent.unsaved.length !== 1 || queue().busy)
                return false
            Find.same(queue().failed, 0, "files that could not be saved")
            Find.same(names(), "clock.xlsx", "unsaved files after saving one")
            Find.same(grid().count, 1, "saved files")
            tile(0).clicked(null)
            return true
        },
        function() {
            var sheet = body()
            if (!sheet)
                return false
            Find.same(sheet.document.place(0, 0, 0, 1, 1).input, "7", "change in a draft that was not saved")
            pageStack.navigateBack()
            return true
        },
        function() {
            if (!isHome() || Recent.latest.fileName !== "clock.xlsx")
                return false
            Find.same(Recent.unsaved.length, 0, "other unsaved files")
            Find.same(unsaved().visible, false, "heading without other unsaved files")
            home.discardAll([Recent.latest.path])
            return true
        },
        function() {
            if (current.accept === undefined)
                return false
            current.accept()
            return true
        },
        function() {
            if (!isHome() || Recent.latest.unsaved)
                return false
            queue().start([folder + "nothing.xlsx"])
            Find.same(queue().busy + " " + grid().enabled, "true false", "tiles while saving")
            return true
        },
        function() {
            if (queue().busy)
                return false
            Find.same(queue().failed, 1, "files that could not be saved, one missing")
            home.openOnceActive(folder + "signed.xlsx", "signed.xlsx")
            return true
        },
        function() {
            var sheet = body()
            if (!sheet)
                return false
            Find.same(sheet.document.place(0, 0, 0, 1, 1).input, "7", "change saved from the list")
            Find.same(sheet.document.unsaved, false, "saved from the list")
            Recent.clear()
            reachedEnd = true
            return true
        }
    ]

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
