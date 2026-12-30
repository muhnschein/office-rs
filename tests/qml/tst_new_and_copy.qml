// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../../qml/pages"
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int stage
    property Item home
    readonly property string folder: Qt.resolvedUrl("../documents").toString().replace("file://", "")
    readonly property string copy: folder + "/signed (copy).xlsx"
    readonly property Item current: pageStack.currentPage
    readonly property bool settled: !!current && !pageStack.busy && current.status === PageStatus.Active
    readonly property var stages: [
        askForNew, chooseFolder, seeFolders, chooseKind, writeAtOnce, backHome,
        askForSlides, seeSlides, backHome,
        openSigned, change, askForCopy, nameCopy, refuseLosses, askForCopy, nameCopy, acceptLosses, seeCopy,
        shareUnsaved, cancelSharing, shareUnsaved, shareWithoutChanges, shareUnsaved, saveAndShare, seeShared, failBeforeSharing,
        meetTakenName, meetChangedFile, copyInstead, copyUnchanged, seeSecondCopy,
        seePicture, openForSharing, replaceBehind, shareReplaced, seeNothingShared, backHome,
        failToMake, backHome
    ]

    function body() {
        var loaded = current.ready ? Find.named(current, "body").item : null
        return loaded && loaded.document && !loaded.document.working ? loaded : null
    }

    function place() {
        return current.canAccept === undefined ? null : Find.named(current, "place")
    }

    function rename(name) {
        Find.named(current, "name").text = name
    }

    function rent() {
        return body().document.place(0, 0, 0, 150, 45).input
    }

    function takeShared() {
        var taken = shares.taken
        shares.taken = ""
        return taken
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
        fields.folder = folder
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
        fields.folder = folder
        Find.same(current.canAccept + " " + Find.named(current, "folder").description, "true ", "folder that keeps files")
        Find.named(current, "newText").clicked(null)
        Find.same(fields.name + "." + fields.extension, "Minutes.docx", "typed name after choosing another kind")
        current.accept()
        Find.same(Find.named(home, "layout").visible, false, "start page in sight while a file is made")
        return true
    }

    function writeAtOnce() {
        if (!current.ready || !body())
            return false
        Find.same(current.path + " " + current.fileName, folder + "/Minutes.docx Minutes.docx", "new text on show")
        if (!body().document.writing)
            return false
        Find.same(body().writing, true, "keyboard ready in a new text")
        Find.same(body().document.unsaved, false, "unsaved before anything is written")
        pageStack.navigateBack()
        return true
    }

    function backHome() {
        return current === home && !home.document && Find.named(home, "layout").visible
    }

    function askForSlides() {
        Find.same(Recent.latest.fileName, "Minutes.docx", "latest file after making one")
        Find.named(home, "newFile").clicked()
        return true
    }

    function askedInFolder(kind) {
        if (!place())
            return false
        place().folder = folder
        Find.named(current, kind).clicked(null)
        return true
    }

    function seeSlides() {
        if (askedInFolder("newSlides")) {
            Files.create(folder + "/New presentation.pptx", "en_GB")
            Files.create(folder + "/New presentation.pptx", "en_GB")
            pageStack.pop(home)
            return false
        }
        if (!current.ready || !body())
            return false
        Find.same(current.fileName + " " + body().document.kind, "New presentation.pptx slides", "new slides on show")
        Find.same(Notices._currentNotice.text, "Couldn't create the file: this name already exists", "notice about a used name")
        pageStack.navigateBack()
        return true
    }

    function openSigned() {
        home.openOnceActive(folder + "/signed.xlsx", "signed.xlsx")
        return true
    }

    function change() {
        if (!body())
            return false
        body().document.changeCell(0, "B3", "1000")
        return true
    }

    function askForCopy() {
        if (!body() || !current.shown || !body().document.unsaved)
            return false
        Find.named(body(), "saveCopy").clicked()
        return true
    }

    function nameCopy() {
        if (!place())
            return false
        Find.same(place().path(), copy, "suggested copy")
        Find.same(Find.named(current, "words").visible, true, "words about unsaved changes")
        Find.same(Find.named(current, "words").text, "Your changes go into the copy, not into signed.xlsx.", "words about unsaved changes")
        place().done()
        return true
    }

    function failToMake() {
        home.passing = true
        Files.create(folder + "/Minutes.docx", "en_GB")
        return true
    }

    function refuseLosses() {
        if (!askedAboutLosses())
            return false
        current.reject()
        return true
    }

    function acceptLosses() {
        if (!askedAboutLosses())
            return false
        current.accept()
        return true
    }

    function askedAboutLosses() {
        if (current.lost === undefined)
            return false
        Find.same(current.fileName + " " + current.lost.length, "signed (copy).xlsx 1", "losses asked about before a copy")
        Find.same(Files.problem(folder, "signed (copy)", "xlsx"), "", "copy written before its losses were accepted")
        return true
    }

    function seeCopy() {
        if (current.path !== copy || !body() || Recent.latest.path !== copy)
            return false
        Find.same(rent() + " " + body().document.unsaved, "1000 false", "copy on show")
        Find.same(Recent.unsaved.length + " " + Recent.latest.unsaved, "0 false", "drafts left behind by a copy")
        body().document.changeCell(0, "B3", "2000")
        return true
    }

    function shareUnsaved() {
        if (!body() || !body().document.unsaved)
            return false
        current.sharer = shares
        Find.named(body(), "share").clicked()
        return true
    }

    function asked() {
        if (current.accept === undefined)
            return false
        Find.same(current.title, "Save before sharing?", "question before sharing")
        return true
    }

    function cancelSharing() {
        if (!asked())
            return false
        current.reject()
        return true
    }

    function shareWithoutChanges() {
        if (current.path === undefined) {
            if (asked())
                Find.named(current, "other").clicked(null)
            return false
        }
        if (current.path !== copy || shares.taken === "")
            return false
        Find.same(takeShared(), copy, "shared without the changes")
        Find.same(body().document.unsaved, true, "unsaved after sharing without the changes")
        return true
    }

    function saveAndShare() {
        if (!asked())
            return false
        current.accept()
        return true
    }

    function seeShared() {
        if (current.path === undefined || shares.taken === "")
            return false
        Find.same(takeShared(), copy, "shared after saving")
        Find.same(body().document.unsaved, false, "unsaved after saving and sharing")
        return true
    }

    function failBeforeSharing() {
        var saving = Find.named(current, "saving")
        saving.sharing = true
        Find.same(current.shown, false, "sheet in sight while it is saved to be shared")
        saving.outcome = { problem: "full", lost: [] }
        saving.settle()
        saving.settle()
        Find.same(current.shown + " " + body().document.checking, "true false", "sheet in sight, and sharing after a failed save")
        return true
    }

    function meetTakenName() {
        Find.named(current, "saving").saveCopy(folder + "/budget.xlsx")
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
        Find.same(place().name, "signed (copy) (copy)", "suggested copy of a copy")
        Find.same(Find.named(current, "words").visible, false, "words about unsaved changes without any")
        rename("Second")
        current.accept()
        return true
    }

    function seeSecondCopy() {
        if (current.fileName !== "Second.xlsx" || !body())
            return false
        Find.same(rent(), "2000", "rent in the second copy")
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
        Find.same(tile.file.fileName, "signed (copy).xlsx", "file left for its copy, with a picture")
        return true
    }

    function openForSharing() {
        if (!backHome())
            return false
        home.openOnceActive(folder + "/Second.xlsx", "Second.xlsx")
        return true
    }

    function replaceBehind() {
        if (!body())
            return false
        other.path = current.path
        return true
    }

    function shareReplaced() {
        if (!other.done)
            return false
        current.sharer = shares
        Find.named(body(), "share").clicked()
        Find.same(body().document.checking, true, "file checked before it is shared")
        return true
    }

    function seeNothingShared() {
        if (body().document.checking)
            return false
        Find.same(takeShared(), "", "shared a file that something else changed")
        Find.same(Notices._currentNotice.text.indexOf("Not shared"), 0, "notice about a changed file")
        pageStack.navigateBack()
        return true
    }

    initialPage: Component { HomePage { } }

    QtObject {
        id: shares

        property string taken

        function share(paths) {
            taken += paths.join()
        }
    }

    Document {
        id: other

        property bool done

        layoutWidth: 400
        onStatusChanged: if (status === "ready" && !unsaved && !done) {
            changeCell(0, "B3", "3000")
            save()
        }
        onSaved: done = true
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (!window.settled || !window.stages[window.stage]())
                return
            ++window.stage
            window.reachedEnd = window.stage === window.stages.length
        }
    }
}
