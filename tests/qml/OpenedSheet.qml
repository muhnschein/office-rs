// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import Alcedo 1.0
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property Item more
    property var steps: []
    property var pageStack: ({
        panelSize: 0,
        push: function(url, properties) {
            root.more = Qt.createComponent(url).createObject(root, properties)
            return root.more
        },
        pop: function() { root.more = null }
    })
    readonly property var page: loader.item
    readonly property var body: page && page.ready ? Find.named(page, "body").item : null
    readonly property var field: body ? Find.named(body, "field") : null
    readonly property var pad: body ? Find.named(body, "pad") : null
    readonly property var motion: body ? Find.named(body, "motion") : null
    readonly property var ownCopy: body ? Find.named(body, "ownCopy") : null
    readonly property var strip: body ? Find.named(body, "strip") : null
    readonly property var bar: body ? Find.named(body, "bar") : null
    readonly property var file: body ? body.document : null

    function middle(name) {
        var area = file.block(0, name, name).area
        return { x: (area.x + area.width / 2) * body.zoom, y: motion.toView((area.y + area.height / 2) * body.zoom) }
    }

    function tap(name) {
        var at = middle(name)
        body.tap(at.x, at.y)
    }

    function label(item, text) {
        for (var i = 0; i < item.children.length; ++i) {
            var child = item.children[i]
            var found = child.line && child.text === text ? child : label(child, text)
            if (found)
                return found
        }
        return null
    }

    function hold(name) {
        var at = middle(name)
        body.hold(at.x, at.y)
    }

    function under(name) {
        var area = file.block(body.page, name, name).area
        return (area.y + area.height) * body.zoom
    }

    function near(found, wanted, what) {
        Find.same(Math.abs(found - wanted) < 1, true, what + " (" + found + ", expected " + wanted + ")")
    }

    function use(name) {
        Find.named(body, "tools").tool(name, "")
    }

    function shows(name) {
        var area = file.block(0, name, name).area
        var x = area.x + area.width / 2
        var y = area.y + area.height / 2
        return file.place(0, x, y, x, y)
    }

    Window {
        width: 540
        height: 960

        Loader {
            id: loader

            Component.onCompleted: setSource("../../qml/pages/DocumentPage.qml", {
                width: 540, height: 960, fileName: "budget.xlsx",
                path: Qt.resolvedUrl("../documents/budget.xlsx").toString().replace("file://", "")
            })
        }
    }
    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: {
            if (!root.body || !root.field)
                return
            while (root.steps.length > 0 && root.steps[0]() !== false)
                root.steps = root.steps.slice(1)
            root.reachedEnd = root.steps.length === 0
        }
    }
}
