// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property var grid
    property int step
    property var steps: [
        function() {
            grid = Find.named(pageStack.currentPage, "recent")
            return !!grid && grid.count > 0
        },
        function() {
            grid.headerItem.height += 2000
            return true
        },
        function() {
            Find.same(grid.contentY - grid.originY, 0, "way from the top after more files are not saved yet")
            grid.positionViewAtIndex(1, GridView.Beginning)
            var before = grid.contentY
            grid.headerItem.height += 500
            Find.same(grid.contentY, before, "place in a list that was scrolled")
            grid.row = 1
            grid.contentY = grid.originY
            Recent.clear()
            return true
        },
        function() {
            if (grid.count > 0)
                return false
            grid.headerItem.height += 3000
            return true
        },
        function() {
            Find.same(grid.contentY - grid.originY, 0, "way from the top without a file below")
            reachedEnd = true
            return true
        }
    ]

    initialPage: Qt.resolvedUrl("../../qml/pages/HomePage.qml")

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (window.steps[window.step]())
                ++window.step
        }
    }
}
