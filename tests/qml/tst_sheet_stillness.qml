// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property real seenAt
    property real roomBefore
    property var steps: [
        scrolled, held, letGo, stoodStill, typed, doneTyping, stoodStill, held, leftForAnotherPage, stoodStill
    ]
    readonly property var pageStack: ({ panelSize: 0 })
    readonly property var motion: Find.named(body, "motion")
    readonly property var grid: Find.named(body, "grid")
    readonly property var panes: Find.named(body, "panes")
    readonly property var head: Find.named(body, "head")
    readonly property bool settled: motion.lift === 0 && !motion.moving

    function rowAt() {
        var area = body.document.block(0, "B8", "B8").area
        return grid.mapToItem(body, 0, 0).y - grid.contentY + motion.toView(area.y * body.zoom)
    }

    function inPlace(what) {
        var now = rowAt()
        Find.same(Math.abs(now - seenAt) < 1, true, what + " (" + now + ", expected " + seenAt + ")")
    }

    function scrolled() {
        if (body.revision === 0 || !settled || head.opacity < 1)
            return false
        Find.same(Find.named(head, "sheets").height > 0, true, "list of sheets in the header")
        grid.contentY = 200
        seenAt = rowAt()
        roomBefore = panes.roomDown
    }

    function held() {
        body.select("B8")
    }

    function letGo() {
        if (!settled || head.visible)
            return false
        inPlace("row once the tools are open")
        Find.same(panes.roomDown, roomBefore, "room for frozen rows while the header is away")
        body.drop()
    }

    function typed() {
        body.type("B8")
    }

    function doneTyping() {
        if (!settled || head.visible)
            return false
        inPlace("row once its cell is open")
        body.drop()
    }

    function leftForAnotherPage() {
        if (!settled || head.visible)
            return false
        page.visible = false
        body.drop()
        page.visible = true
    }

    function stoodStill() {
        if (!settled || head.opacity < 1)
            return false
        inPlace("row once the gap is closed")
    }

    Item {
        id: page

        width: 540
        height: 960

        SheetBody {
            id: body

            anchors.fill: parent
            title: "budget.xlsx"
            document: Document {
                path: Qt.resolvedUrl("../documents/budget.xlsx").toString().replace("file://", "")
                layoutWidth: 400
            }
        }
    }
    Timer {
        interval: 10
        repeat: true
        running: !root.reachedEnd
        onTriggered: {
            while (root.steps.length > 0 && root.steps[0]() !== false)
                root.steps = root.steps.slice(1)
            root.reachedEnd = root.steps.length === 0
        }
    }
}
