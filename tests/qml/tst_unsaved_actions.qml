// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

TwoDrafts {
    id: window

    function saved() {
        for (var i = 0; i < files.count; ++i) {
            if (files.itemAt(i).file.fileName === "budget.xlsx")
                return files.itemAt(i).file
        }
        return {}
    }

    steps: openTwo.concat([
        function() {
            if (!isHome() || home.document || names() !== "clock.xlsx")
                return false
            Recent.toggle(Recent.latest.path)
            tap(tile(0))
            home.showMore()
            return true
        },
        function() {
            if (!Find.named(current, "saveFiles"))
                return false
            Find.same(Find.named(current, "remove").visible, false, "removing unsaved files")
            Find.named(current, "discard").clicked(null)
            return true
        },
        function() {
            if (current.accept === undefined)
                return false
            Find.same(current.title + " " + current.acceptText, "Discard changes? Discard", "question before discarding")
            current.reject()
            return true
        },
        function() {
            if (!isHome())
                return false
            Find.same(Recent.unsaved.length + " " + Recent.selectedCount, "1 2", "files after keeping the changes")
            tap(tile(0))
            Recent.toggle("/nowhere/Old letter.docx")
            Find.same(Recent.selectedCount + " " + Recent.selectedUnsaved, "2 1", "a missing file selected with an unsaved one")
            home.showMore()
            return true
        },
        function() {
            if (!Find.named(current, "saveFiles"))
                return false
            Find.named(current, "saveFiles").clicked(null)
            return true
        },
        function() {
            if (!isHome() || Recent.latest.unsaved || queue().busy)
                return false
            Find.same(queue().failed, 0, "files that could not be saved")
            Find.same(names(), "clock.xlsx", "unsaved files after saving one")
            Find.same(Recent.latest.fileName + " " + Recent.latest.unsaved, "budget.xlsx false", "file saved from the list")
            tap(tile(0))
            return true
        },
        function() {
            var sheet = body()
            if (!sheet)
                return false
            Find.same(sheet.document.place(0, 0, 0, 1, 1).input, "7", "change in a draft that was not saved")
            pageStack.navigateBack()
            return true
        },
        function() {
            if (!isHome() || Recent.latest.fileName !== "clock.xlsx")
                return false
            Find.same(Recent.unsaved.length, 0, "other unsaved files")
            Find.same(unsaved().visible, false, "heading without other unsaved files")
            if (!saved().picture)
                return false
            Recent.toggle(Recent.latest.path)
            Recent.toggle(saved().path)
            Find.same(Recent.selectedCount + " " + Recent.selectedUnsaved, "2 1", "a saved file selected with an unsaved one")
            home.showMore()
            return true
        },
        function() {
            if (!Find.named(current, "discard"))
                return false
            Find.named(current, "discard").clicked(null)
            return true
        },
        function() {
            if (current.accept === undefined)
                return false
            current.accept()
            return true
        },
        function() {
            if (!isHome() || home.status !== PageStatus.Active || Recent.latest.unsaved)
                return false
            Find.same(saved().picture !== "", true, "picture of the saved file kept")
            home.save([folder + "nothing.xlsx", folder + "notes.rtf"])
            home.openOnceActive(folder + "budget.xlsx", "budget.xlsx")
            home.work()
            Find.same(queue().busy + " " + grid().enabled, "true false", "tiles while saving")
            return true
        },
        function() {
            var sheet = body()
            if (!sheet)
                return false
            Find.same(queue().failed, 1, "files that could not be saved, one missing and one without changes")
            Find.same(sheet.document.place(0, 0, 0, 1, 1).input, "7", "change saved from the list")
            Find.same(sheet.document.unsaved, false, "saved from the list")
            Recent.clear()
            reachedEnd = true
            return true
        }
    ])

    Repeater {
        id: files

        model: Recent

        Item {
            readonly property var file: model
        }
    }
}
