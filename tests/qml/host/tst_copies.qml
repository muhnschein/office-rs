// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

QtObject {
    id: root

    property bool reachedEnd
    property var made: []
    property var copies: []
    property int checks
    readonly property string folder: Qt.resolvedUrl("../../documents").toString().replace("file://", "")
    readonly property string sheet: folder + "/New spreadsheet.xlsx"

    property Document document: Document {
        layoutWidth: 400
        onStatusChanged: {
            if (status !== "ready" || lastStep > 0 || working)
                return
            checkFile()
            root.same(checking, true, "checking after checkFile()")
            root.same(kind + " " + unsaved, "sheet false", "kind of the new file, and unsaved")
            changeCell(0, "A1", "1000")
            saveCopy(root.folder + "/First.xlsx")
            root.same(saving, true, "saving after saveCopy()")
            saveCopy(root.folder + "/Second.xlsx")
            save()
        }
        onChecked: {
            root.checks += 1
            root.same(asRead + " " + checking, "true false", "new file is the one on disk, and checking after it")
        }
        onCopied: root.copied(path, problem, lost)
        onSaved: console.error("FAILED: a save during a copy was done")
    }
    property Document copy: Document {
        layoutWidth: 400
        onStatusChanged: if (status === "ready" && !working) {
            root.same(place(0, 0, 0, 10, 10).text, "1000", "text in the copy")
            var at = recall()
            root.same(at.page + " " + at.x + " " + at.y, "0 0 0", "place remembered for the copy")
            root.same(Recent.latest.path, path, "latest file")
            root.document.saveCopy(root.folder + "/gone/Third.xlsx")
        }
    }

    function meet(path, problem) {
        made = made.concat([path.split("/").pop() + " " + problem])
        if (made.length === 1)
            Files.create(sheet, "de_DE")
        else if (made.length === 2)
            Files.create(folder + "/Notes.txt", "de_DE")
        else {
            same(made.join(), "New spreadsheet.xlsx ,New spreadsheet.xlsx taken,Notes.txt name", "created files")
            same(Files.freeName(folder, "New spreadsheet", "xlsx"), "New spreadsheet 2", "next free name")
            same(Files.problem(folder, "New spreadsheet", "xlsx"), "taken", "problem of a used name")
            same(Files.pathOf(folder, "New spreadsheet", "xlsx"), sheet, "place of a used name")
            same(Files.folderProblem(folder), "", "folder that keeps files")
            same(Files.folderProblem("/dev/shm"), "passing", "folder in memory only")
            same(Files.folderProblem("/nowhere"), "read-only", "folder that is not there")
            document.path = sheet
        }
    }

    function copied(path, problem, lost) {
        copies = copies.concat([path.split("/").pop() + " " + problem + lost.length])
        same(document.saving, false, "saving after a copy")
        same(document.unsaved, true, "unsaved after a copy")
        if (copies.length === 1) {
            same(Files.problem(folder, "Second", "xlsx"), "", "copy asked for during another")
            document.rememberIn(path, 0, 0, 0)
            copy.path = path
            return
        }
        same(checks, 1, "answers to one checkFile()")
        same(copies.join(), "First.xlsx 0,Third.xlsx unwritable0", "copies")
        same(Recent.forget([copy.path]), true, "copy taken off the list")
        reachedEnd = true
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }

    Component.onCompleted: {
        same(["text", "sheet", "slides", "other"].map(Files.extensionOf).join(), "docx,xlsx,pptx,", "endings")
        same(Files.folderOf(sheet), folder, "folder of a file")
        same(Files.folderOf("/nowhere/a.docx"), "", "folder that is not there")
        same(Files.problem(folder, "a/b", "docx"), "unusable", "problem of a name with a slash")
        same(Files.pathOf(folder, " Minutes ", "docx"), folder + "/Minutes.docx", "place of a new file")
        Files.created.connect(meet)
        Files.create(sheet, "de_DE")
    }
}
