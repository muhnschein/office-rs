// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0
import "find.js" as Find

TwoDrafts {
    steps: openTwo.concat([
        function() { return openNext("talk.pptx") },
        function() {
            if (!body())
                return false
            pageStack.navigateBack()
            return true
        },
        function() {
            if (!isHome() || Recent.latest.fileName !== "talk.pptx" || Recent.unsaved.length !== 2)
                return false
            Find.same(names(), "budget.xlsx clock.xlsx", "unsaved files below the latest")
            Find.same(unsaved().visible, true, "heading of the unsaved files")
            Find.same(Find.named(latest(), "unsavedLine").visible, false, "line under a saved file")
            Find.same(text(tile(1), "name"), "clock.xlsx", "name of the second unsaved file")
            Find.same(tile(0).mapToItem(home, 0, 0).x, grid().mapToItem(home, 0, 0).x, "left edge of the unsaved files")
            Find.same(tile(1).width + " " + tile(1).height, grid().cellWidth + " " + grid().cellHeight, "size of an unsaved file")
            home.clear()
            remorse().trigger()
            return true
        },
        function() {
            if (Recent.count !== 2)
                return false
            Find.same(Recent.latest.fileName + " " + names(), "budget.xlsx clock.xlsx", "files after clearing the list")
            Find.same(Find.named(latest(), "unsavedLine").visible, true, "line under an unsaved file")
            Find.same(Find.named(home, "clear").wanted, false, "menu entry to clear a list of unsaved files")
            home.openOnceActive(folder + "talk.pptx", "talk.pptx")
            return true
        },
        function() {
            if (!body())
                return false
            pageStack.navigateBack()
            return true
        },
        function() {
            if (!isHome() || Recent.unsaved.length !== 2)
                return false
            drag().begin(latest(), 0, 5, 5)
            Find.same(acts() + " " + shares(), "true true", "buttons for a saved file")
            dragTo(tile(1))
            Find.same(Recent.selectedCount + " " + Recent.selectedUnsaved, "3 2", "files after dragging over all")
            Find.same(acts() + " " + shares(), "false true", "buttons for saved and unsaved files")
            dragTo(tile(0))
            Find.same(Recent.selectedCount, 2, "files after dragging back")
            drag().letGo(latest())
            Recent.unselect()
            hold(tile(0))
            Find.same(Recent.selectedPaths().join(), folder + "budget.xlsx", "file held among the unsaved files")
            drag().letGo(touch())
            Find.same(acts() + " " + shares(), "true true", "buttons for an unsaved file")
            home.share()
            return true
        },
        function() {
            if (current.accept === undefined)
                return false
            Find.same(current.title, "Share without the latest changes?", "question before sharing")
            Find.same(current.text.indexOf("%n of the selected file"), -1, "number in the question before sharing")
            current.reject()
            return true
        },
        function() {
            if (!isHome())
                return false
            Find.same(home.sharing, undefined, "shared after saying no")
            Recent.clear()
            reachedEnd = true
            return true
        }
    ])
}
