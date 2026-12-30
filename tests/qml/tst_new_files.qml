// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "find.js" as Find

PassedOnFile {
    stages: [
        askForNew, chooseFolder, seeFolders, chooseKind, writeAtOnce, seeStartPage,
        askForSlides, seeSlides, seeStartPage,
        failToMake, seeStartPage
    ]

    function seeStartPage() {
        return backHome() && Find.named(home, "layout").visible
    }

    function askForNew() {
        home = current
        Find.named(home, "newFile").clicked()
        return true
    }

    function chooseFolder() {
        if (!place())
            return false
        Find.same(Find.named(current, "name").focus, true, "keyboard ready for the name")
        Find.named(current, "folder").clicked(null)
        return true
    }

    function seeFolders() {
        if (current.dialogTitle === undefined)
            return false
        Find.same(current.dialogTitle, "Select", "word that accepts a folder")
        pageStack.navigateBack()
        return true
    }

    function chooseKind() {
        var fields = place()
        if (!fields)
            return false
        Find.same(Find.named(current, "name").focus, false, "keyboard over the folder just chosen")
        Find.same(fields.name + fields.folder, "New text document" + StandardPaths.documents, "first name and folder")
        fields.folder = folder.slice(0, -1)
        Find.same(Find.named(current, "name").selectedText, fields.name, "selected part of a name nobody typed")
        Find.named(current, "newSheet").clicked(null)
        Find.same(fields.name + "." + fields.extension, "New spreadsheet.xlsx", "name of a new sheet")
        Find.same(Find.named(current, "newSheet").chosen + " " + Find.named(current, "newText").chosen, "true false", "kinds marked as chosen")
        rename("budget")
        Find.same(current.canAccept + " " + Find.named(current, "name").label, "false A file with this name already exists", "name in use")
        rename("a/b")
        Find.same(current.canAccept + " " + Find.named(current, "name").label, "false This name can't be used", "name with a slash")
        rename("")
        Find.same(current.canAccept + " " + Find.named(current, "name").errorHighlight, "false false", "empty name")
        rename("Minutes")
        fields.folder = "/dev/shm"
        Find.same(current.canAccept + " " + Find.named(current, "folder").description, "false Kirjo can only keep files in Documents, in Downloads and on memory cards", "folder that goes with the app")
        fields.folder = "/nowhere"
        Find.same(current.canAccept + " " + Find.named(current, "folder").description, "false This folder can't be changed", "folder that can't be changed")
        fields.folder = folder.slice(0, -1)
        Find.same(current.canAccept + " " + Find.named(current, "folder").description, "true ", "folder that keeps files")
        Find.named(current, "newText").clicked(null)
        Find.same(fields.name + "." + fields.extension, "Minutes.docx", "typed name after choosing another kind")
        current.accept()
        Find.same(Find.named(home, "layout").visible, false, "start page in sight while a file is made")
        return true
    }

    function writeAtOnce() {
        if (!current.ready || !sheet())
            return false
        Find.same(current.path + " " + current.fileName, folder + "Minutes.docx Minutes.docx", "new text on show")
        if (!sheet().document.writing)
            return false
        Find.same(sheet().writing, true, "keyboard ready in a new text")
        Find.same(sheet().document.unsaved, false, "unsaved before anything is written")
        pageStack.navigateBack()
        return true
    }

    function askForSlides() {
        Find.same(Recent.latest.fileName, "Minutes.docx", "latest file after making one")
        Find.named(home, "newFile").clicked()
        return true
    }

    function askedInFolder(kind) {
        if (!place())
            return false
        place().folder = folder.slice(0, -1)
        Find.named(current, kind).clicked(null)
        return true
    }

    function seeSlides() {
        if (askedInFolder("newSlides")) {
            Files.create(folder + "New presentation.pptx", "en_GB")
            Files.create(folder + "New presentation.pptx", "en_GB")
            pageStack.pop(home)
            return false
        }
        if (!current.ready || !sheet())
            return false
        Find.same(current.fileName + " " + sheet().document.kind, "New presentation.pptx slides", "new slides on show")
        Find.same(Notices._currentNotice.text, "Couldn't create the file: this name already exists", "notice about a used name")
        pageStack.navigateBack()
        return true
    }

    function failToMake() {
        home.passing = true
        Files.create(folder + "Minutes.docx", "en_GB")
        return true
    }
}
