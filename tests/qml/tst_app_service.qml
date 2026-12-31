// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Nemo.DBus 2.0
import "../../qml"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var heard: []
    readonly property var platform: ({ type: "a{sv}", value: {} })
    property var calls: [
        { method: "Activate", given: [platform], heard: "activated" },
        { method: "Open", given: [files(["file:///a.docx", "file:///b.docx"]), platform], heard: "file:///a.docx" },
        { method: "Open", given: [files([]), platform], heard: "activated" },
        { method: "openFiles", given: [files(["file:///c.docx"])], heard: "file:///c.docx" },
        { method: "openFiles", given: [files([])], heard: "activated" }
    ]

    function files(urls) {
        return { type: "as", value: urls }
    }

    function next() {
        if (calls.length === 0) {
            reachedEnd = true
            return
        }
        var call = calls.shift()
        heard = []
        app.typedCall(call.method, call.given, function() {
            Find.same(heard.join(" "), call.heard, "heard after " + call.method)
            next()
        }, function(error) {
            console.error("FAILED: " + call.method + ": " + error)
        })
    }

    AppService {
        onActivated: root.heard.push("activated")
        onOpened: root.heard.push(url)
    }

    DBusInterface {
        id: app

        service: "io.github.muhnschein.alcedo"
        path: "/io/github/muhnschein/alcedo"
        iface: "org.freedesktop.Application"
    }

    Component.onCompleted: next()
}
