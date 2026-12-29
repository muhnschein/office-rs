// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Nemo.DBus 2.0
import "../../qml"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var heard: []
    property var calls: [
        { method: "Activate", given: [], heard: "activated" },
        { method: "Open", given: [["file:///a.docx", "file:///b.docx"]], heard: "file:///a.docx" },
        { method: "Open", given: [[]], heard: "activated" }
    ]

    function next() {
        if (calls.length === 0) {
            reachedEnd = true
            return
        }
        var call = calls.shift()
        heard = []
        var given = call.given.map(function(urls) { return { type: "as", value: urls } })
        app.typedCall(call.method, given.concat({ type: "a{sv}", value: {} }), function() {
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

        service: "io.github.muhnschein.kirjo"
        path: "/io/github/muhnschein/kirjo"
        iface: "org.freedesktop.Application"
    }

    Component.onCompleted: next()
}
