// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

TwoDrafts {
    id: window

    function scrollDown() {
        grid().headerItem.height += 2000
        grid().contentY = grid().originY + 1000
        grid().row = 1
    }

    function fromTop() {
        return grid().contentY - grid().originY
    }

    function openBelow(name) {
        if (!isHome() || home.document)
            return false
        scrollDown()
        Find.same(fromTop(), 1000, "way from the top after scrolling")
        return openNext(name)
    }

    function isBackFrom(name) {
        if (!isHome() || home.document)
            return false
        Find.same(Recent.latest.fileName, name, "file on top of the list")
        Find.same(fromTop(), 0, "way from the top after opening " + name)
        Find.same(grid().row, -1, "row to go to when the phone turns after opening " + name)
        return true
    }

    steps: openTwo.slice(0, 2).concat([
        function() { return openBelow("budget.xlsx") },
        function() { return change() },
        function() { return isBackFrom("budget.xlsx") },
        function() { return openBelow("clock.xlsx") },
        function() { return change() },
        function() { return isBackFrom("clock.xlsx") },
        function() {
            scrollDown()
            var file = Recent.pathAt(Recent.count - 1)
            Find.same(Recent.forget([file]), true, "removing the last file")
            Find.same(fromTop(), 1000, "way from the top after removing a file")
            Find.same(grid().row, 1, "row to go to when the phone turns after removing a file")
            reachedEnd = true
            return true
        }
    ])
}
