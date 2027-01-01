// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var steps: [heldLow, turnedWithTools, typed, turnedOutOfSight]
    readonly property var pageStack: ({ panelSize: 0 })
    readonly property var motion: Find.named(body, "motion")
    readonly property var grid: Find.named(body, "grid")
    readonly property var head: Find.named(body, "head")
    readonly property bool settled: motion.lift === 0 && !motion.moving

    function heldLow() {
        if (body.revision === 0 || !settled || head.opacity < 1)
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
        body.drop()
    }

    function typed() {
        if (!settled || head.opacity < 1)
            return false
        body.type("B3")
    }

    function turnedOutOfSight() {
        if (!settled || head.visible)
            return false
        var top = body.cellArea.y * body.zoom
        grid.contentY = top + 300
        page.width = 900
        Find.same(grid.contentY <= top, true, "open cell in sight after turning the phone")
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
