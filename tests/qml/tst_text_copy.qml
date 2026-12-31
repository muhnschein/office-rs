// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "find.js" as Find

EditedSheet {
    id: window

    property string heading
    property int headings
    property real placeBefore

    fileName: "guide.docx"
    stages: [openSheet, openContents, chooseHeading, copyThere, seeCopy, seeContents]

    function openContents() {
        if (!sheet() || !current.contents)
            return false
        pageStack.navigateForward()
        return true
    }

    function chooseHeading() {
        if (!Find.named(current, "titles"))
            return false
        heading = current.titles[3].text
        headings = current.titles.length
        current.chosen(3)
        return true
    }

    function copyThere() {
        var body = sheet()
        if (!body || body.titleInView(body.titles()) !== 3)
            return false
        placeBefore = body.position().y
        Find.named(current, "saving").saveCopy(folder + "Copied guide.docx")
        return true
    }

    function seeCopy() {
        var body = current.fileName === "Copied guide.docx" ? sheet() : null
        if (!body || !body.arrived() || !current.contents)
            return false
        Find.same(Recent.latest.place, heading, "heading remembered for the copy")
        Find.same(Math.abs(body.position().y - placeBefore) < 1, true, "copy opened at " + body.position().y + ", left at " + placeBefore)
        Find.same(body.titleInView(body.titles()), 3, "current heading in the copy")
        pageStack.navigateForward()
        return true
    }

    function seeContents() {
        var titles = Find.named(current, "titles")
        if (!titles)
            return false
        Find.same(titles.count, headings, "headings listed for the copy")
        return true
    }

    onStageChanged: reachedEnd = stage === stages.length
}
