// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Nemo.DBus 2.0
import Alcedo 1.0
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var window
    property Item earlier
    property var steps: [openFirst, openAgain, openReplaced, replace, openReplacement, openOther, openDuringTransition, openOutOfReach, openFailedAgain, openShared]
    property var settled
    readonly property string folder: Qt.resolvedUrl("../documents/").toString()
    readonly property string replaced: "file://" + StandardPaths.home + "/replaced.docx"
    readonly property string outOfReach: "file://" + StandardPaths.home + "/Music/gone.docx"

    function open(url, answered) {
        var given = [{ type: "as", value: [url] }, { type: "a{sv}", value: {} }]
        app.typedCall("Open", given, answered || function() { }, function(error) {
            console.error("FAILED: Open: " + error)
        })
    }

    function shows(name) {
        return function(page) {
            if (page.fileName !== name || !page.ready && !page.failed)
                return false
            Find.same(window.pageStack.depth, 2, "pages below " + name)
            return true
        }
    }

    function openFirst() {
        open(folder + "letter.docx")
        return shows("letter.docx")
    }

    function openAgain(page) {
        earlier = page
        var answered = false
        open(folder + "letter.docx", function() { answered = true })
        return function(current) {
            if (!answered)
                return false
            Find.same(current === earlier, true, "page kept for a file that is open already")
            return true
        }
    }

    function openReplaced(page) {
        open(replaced)
        return function(current) {
            if (!shows("replaced.docx")(current))
                return false
            Find.same(current.failed, false, "letter that is replaced later opens")
            earlier = current
            return true
        }
    }

    function replace(page) {
        var request = new XMLHttpRequest()
        request.open("PUT", replaced)
        request.send("another letter")
        return function() { return request.readyState === XMLHttpRequest.DONE }
    }

    function openReplacement(page) {
        open(replaced)
        return function(current) {
            return current !== earlier && shows("replaced.docx")(current)
        }
    }

    function openOther(page) {
        open(folder + "bud%67et.xlsx")
        return function(current) {
            if (!shows("budget.xlsx")(current))
                return false
            Find.same(current.path, folder.replace("file://", "") + "budget.xlsx", "path of the second file")
            Find.named(current, "body").item.moveTo(1, 0, 300)
            return true
        }
    }

    function openDuringTransition(page) {
        window.pageStack.push(Qt.resolvedUrl("../../qml/pages/AboutPage.qml"))
        Find.same(window.pageStack.busy, true, "page on its way in")
        window.openFile(folder + "talk.pptx")
        window.openFile("https://example.org/a.docx")
        return shows("talk.pptx")
    }

    function openOutOfReach(page) {
        open(outOfReach)
        return function(current) {
            if (!shows("gone.docx")(current))
                return false
            Find.same(Find.named(current, "problem").text, "Alcedo isn't allowed to open files in this folder", "problem of a file in Music")
            earlier = current
            return true
        }
    }

    function openFailedAgain(page) {
        open(outOfReach)
        return function(current) {
            return current !== earlier && shows("gone.docx")(current)
        }
    }

    function openShared(page) {
        var kind = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        var configuration = { mimeType: kind, resources: [folder.replace("file://", "") + "budget.xlsx"] }
        share.typedCall("share", [{ type: "a{sv}", value: configuration }], function() { }, function(error) {
            console.error("FAILED: share: " + error)
        })
        return function(current) {
            if (!shows("budget.xlsx")(current) || Recent.latest.path !== current.path)
                return false
            var place = Find.named(current, "body").item.position()
            Find.same(place.page + " " + Math.round(place.y), "1 300", "place of a file another app opens again")
            return true
        }
    }

    function look() {
        var stack = window.pageStack
        var page = stack.currentPage
        if (!page || stack.busy || settled && !settled(page))
            return
        settled = undefined
        if (steps.length > 0)
            settled = steps.shift()(page)
        else
            reachedEnd = true
    }

    DBusInterface {
        id: app

        service: "io.github.muhnschein.alcedo"
        path: "/io/github/muhnschein/alcedo"
        iface: "org.freedesktop.Application"
    }

    DBusInterface {
        id: share

        service: "io.github.muhnschein.alcedo"
        path: "/share/files"
        iface: "org.sailfishos.share"
    }

    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: root.look()
    }

    Component.onCompleted: {
        var made = Qt.createComponent(Qt.resolvedUrl("../../qml/harbour-alcedo.qml"))
        window = made.createObject(root)
        if (!window)
            console.error("FAILED: " + made.errorString())
    }
}
