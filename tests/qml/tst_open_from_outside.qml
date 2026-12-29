// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Nemo.DBus 2.0
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var window
    property int step
    property Item letter
    readonly property string folder: Qt.resolvedUrl("../documents/").toString()

    function open(url, answered) {
        ++step
        var given = [{ type: "as", value: [url] }, { type: "a{sv}", value: {} }]
        app.typedCall("Open", given, answered || function() { }, function(error) {
            console.error("FAILED: Open: " + error)
        })
    }

    function openOther() {
        Find.same(window.pageStack.currentPage === letter, true, "page kept for a file that is open already")
        open(folder + "bud%67et.xlsx")
    }

    function look() {
        var stack = window.pageStack
        var page = stack.currentPage
        if (!page || stack.busy)
            return
        if (step === 0) {
            open(folder + "letter.docx")
        } else if (step === 1 && page.ready) {
            letter = page
            Find.same(page.fileName, "letter.docx", "file from outside")
            Find.same(stack.depth, 2, "pages below a file from outside")
            open(folder + "letter.docx", openOther)
        } else if (step === 3 && page.fileName === "budget.xlsx") {
            Find.same(page.path, folder.replace("file://", "") + "budget.xlsx", "path of the second file")
            Find.same(stack.depth, 2, "pages below the second file")
            reachedEnd = true
        }
    }

    DBusInterface {
        id: app

        service: "io.github.muhnschein.kirjo"
        path: "/io/github/muhnschein/kirjo"
        iface: "org.freedesktop.Application"
    }

    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: root.look()
    }

    Component.onCompleted: {
        var made = Qt.createComponent(Qt.resolvedUrl("../../qml/harbour-kirjo.qml"))
        window = made.createObject(root)
        if (!window)
            console.error("FAILED: " + made.errorString())
    }
}
