// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "find.js" as Find

PassedOnFile {
    fileName: "budget.xlsx"
    stages: [openSheet, meetTakenName, meetChangedFile, copyInstead, copyUnchanged, seeCopy, seePicture]

    function meetTakenName() {
        if (!sheet())
            return false
        Find.named(current, "saving").saveCopy(folder + "signed.xlsx")
        Find.same(current.shown, false, "sheet in sight during a copy")
        return true
    }

    function meetChangedFile() {
        if (!current.shown)
            return false
        Find.same(Notices._currentNotice.text, "Not saved: a file with this name already exists", "notice about a used name")
        var saving = Find.named(current, "saving")
        saving.outcome = { problem: "changed", lost: [] }
        saving.settle()
        return true
    }

    function copyInstead() {
        if (current.otherText === undefined)
            return false
        Find.same(current.title + " " + current.otherText, "Replace the file? Save a copy", "question about a changed file")
        Find.named(current, "other").clicked(null)
        return true
    }

    function copyUnchanged() {
        if (!place())
            return false
        Find.same(place().name, "budget (copy)", "suggested copy")
        Find.same(Find.named(current, "words").visible, false, "words about unsaved changes without any")
        rename("Second")
        current.accept()
        return true
    }

    function seeCopy() {
        if (current.fileName !== "Second.xlsx" || !sheet())
            return false
        Find.same(rent(sheet()), "820", "rent in the copy")
        Find.same(home.discarding, false, "file without changes treated as discarded")
        pageStack.navigateBack()
        return true
    }

    function seePicture() {
        if (!backHome())
            return false
        var grid = Find.named(home, "recent")
        grid.currentIndex = 0
        var tile = grid.currentItem
        if (tile.file.picture === "")
            return false
        Find.same(tile.file.fileName, "budget.xlsx", "file left for its copy, with a picture")
        return true
    }
}
