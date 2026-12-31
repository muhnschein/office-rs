// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property real seenAt
    property real roomBefore
    property var steps: [
        scrolled, held, letGo, stoodStill, typed, doneTyping, stoodStill, held, leftForAnotherPage, stoodStill,
        hardlyScrolled, typedAbove, dropped, stoodStill, heldAbove, heldAnother, dropped, stoodStill, atTheTop, typedAbove, dropped,
        stoodStill, turned, hardlyScrolled, typedAbove, heldAnother, dropped, stoodStill,
        hardlyScrolled, heldAbove, handleTaken, dropped, uprightAgain, heldLow, turnedWithTools, dropped,
        stoodStillAtTop, typedAbove, turnedOutOfSight, dropped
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
        Find.same(Find.named(head, "tabs").visible, true, "names of the sheets in the header")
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

    function startAt(place) {
        grid.contentY = place
        seenAt = rowAt()
    }

    function hardlyScrolled() {
        if (!settled || head.opacity < 1)
            return false
        startAt(40)
    }

    function turned() {
        page.width = 1200
        page.height = 900
        body.turned = true
    }

    function uprightAgain() {
        if (!settled || head.opacity < 1)
            return false
        page.width = 540
        page.height = 960
        body.turned = false
        grid.contentY = 0
    }

    function heldLow() {
        if (!settled || head.opacity < 1)
            return false
        body.select("B8")
        motion.arrive()
        Find.same(grid.contentY, 0, "place of a sheet whose tools fit below the cell")
        body.turned = true
        Find.same(motion.moving, true, "tools change their height when the phone is turned")
        page.width = 960
        page.height = 400
    }

    function turnedWithTools() {
        if (!settled)
            return false
        Find.same(motion.at + motion.size <= grid.contentY + grid.height, true, "tools in sight after turning the phone (" + (motion.at + motion.size) + ", " + grid.contentY + ", " + grid.height + ")")
        grid.contentY = 0
    }

    function stoodStillAtTop() {
        if (!settled || head.opacity < 1)
            return false
    }

    function turnedOutOfSight() {
        if (!settled || head.visible)
            return false
        var top = body.cellArea.y * body.zoom
        grid.contentY = top + 300
        page.width = 900
        Find.same(grid.contentY <= top, true, "open cell in sight after turning the phone")
        grid.contentY = 0
    }

    function atTheTop() {
        startAt(0)
    }

    function typedAbove() {
        body.type("B3")
    }

    function heldAbove() {
        body.select("B3")
    }

    function heldAnother() {
        if (!settled || head.visible)
            return false
        body.select("B5")
    }

    function handleTaken() {
        if (!settled || head.visible)
            return false
        motion.close()
    }

    function dropped() {
        if (!settled || head.visible)
            return false
        Find.same(grid.contentY, 0, "place of a sheet that has nothing more to give")
        body.drop()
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
