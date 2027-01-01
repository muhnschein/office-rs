// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var opened: []
    property Item menu
    property var steps: [
        menuInSight, slidOverThePad, pulledOffToTheSide, listed, added, severalSheets, renaming, checkedNames, renamed, undone, undoneTwice, addedAgain, wentThere, typedOnOther, deletedOther,
        backAfterUndo, deletedShown, deletedUnseen, deletedFirst, deletedLast, menuItemsLeft, onlySheet
    ]
    readonly property Item upper: opened.length > 0 ? opened[opened.length - 1] : null
    readonly property var pageStack: ({
        panelSize: 0,
        previousPage: function(page) { return root },
        push: function(url, properties) {
            var made = Qt.createComponent(url).createObject(root, properties)
            made.visible = true
            root.opened = root.opened.concat([made])
            return made
        },
        pop: function() {
            var closed = root.upper
            root.opened = root.opened.slice(0, -1)
            closed.destroy()
        }
    })
    readonly property var file: body.document
    readonly property var motion: Find.named(body, "motion")
    readonly property var grid: Find.named(body, "grid")
    readonly property var pulley: Find.named(body, "pulley")

    function names() {
        var found = []
        for (var page = 0; page < file.pageCount; ++page)
            found.push(file.pageName(page))
        return found.join()
    }

    function rows(item) {
        var found = item.objectName === "sheet" ? [item] : []
        for (var i = 0; item.children && i < item.children.length; ++i)
            found = found.concat(rows(item.children[i]))
        return found.sort(function(one, other) { return one.sheet - other.sheet })
    }

    function openList() {
        Find.named(body, "other").clicked(null)
        Find.named(upper, "list").forceLayout()
        return rows(upper)
    }

    function choose(sheet, name) {
        Find.named(openList()[sheet].openMenu(), name).clicked(null)
    }

    function shown(names, page, what) {
        if (file.working || body.blocked)
            return false
        Find.same(root.names(), names, "sheets " + what)
        Find.same(body.page, page, "sheet shown " + what)
        Find.same(Find.named(body, "header").description, file.pageCount > 1 ? file.pageName(page) : "", "name shown " + what)
        return true
    }

    function menuInSight() {
        if (!file.revision)
            return false
        width = 960
        height = 540
        var last = Find.named(body, "search")
        var menu = last.parent.parent
        var end = last.mapToItem(menu, 0, last.height).y
        Find.same(end > 5 * last.height, true, "all entries above the last one")
        Find.same(menu.flickable.mapToItem(root, 0, end).y <= height, true, "last entry of the open menu in sight on a turned phone")
        width = 540
        height = 960
        body.type("A5")
    }

    function slidOverThePad() {
        var pad = Find.named(body, "pad")
        if (pad.shown < 1)
            return false
        Find.same(pulley.interactive, true, "menu while a cell is open")
        pad.touch(1, 10, pad.height / 2)
        pad.drag(1, 10, pad.height - 1)
        Find.same(pulley.interactive, false, "menu under a finger that slides over the pad")
        pad.finish(1)
        Find.same(pulley.interactive, true, "menu once the finger is gone")
        body.drop()
        motion.arrive()
    }

    function pulledOffToTheSide() {
        var fingers = Find.named(body, "fingers")
        function follows(x, y, dx, dy) {
            grid.contentX = x
            grid.contentY = y
            fingers.led(0, 0)
            fingers.led(dx, dy)
            return grid.flickableDirection
        }
        Find.same(follows(100, 0, 3, 40), Flickable.VerticalFlick, "straight pull at the top left to the menu")
        Find.same(follows(100, 0, 40, 40), Flickable.HorizontalAndVerticalFlick, "slanted drag at the top")
        Find.same(follows(100, 0, -40, 0), Flickable.HorizontalAndVerticalFlick, "drag sideways at the top")
        Find.same(follows(100, 0, 0, -40), Flickable.HorizontalAndVerticalFlick, "drag up at the top")
        Find.same(follows(100, 80, 0, 40), Flickable.HorizontalAndVerticalFlick, "pull further down")
        Find.same(follows(0, 80, 40, 0), Flickable.VerticalFlick, "drag to the right at the first column")
        Find.same(follows(0, 80, -40, 0), Flickable.HorizontalAndVerticalFlick, "drag to the left at the first column")
        grid.contentX = 0
        grid.contentY = 0
    }

    function listed() {
        if (!file.revision)
            return false
        grid.contentY = 300
        body.select("B3")
        var list = openList()
        Find.same(body.mode, "", "selection behind the list")
        Find.same(list.map(function(row) { return Find.named(row, "name").text }).join(), "Budget,Rows", "names in the list")
        Find.same(Find.named(list[0], "name").color.toString(), Theme.highlightColor.toString(), "colour of the sheet shown")
        Find.same(Find.named(list[1], "name").color.toString(), Theme.primaryColor.toString(), "colour of another sheet")
        Find.named(upper, "add").clicked(null)
        Find.same(opened.length, 0, "pages open after adding a sheet")
        Find.same(body.blocked, true, "sheet waits for the new one")
        Find.same(Find.named(body, "other").enabled, false, "way to other sheets while one is added")
    }

    function added() {
        if (!shown("Budget,Sheet1,Rows", 1, "after adding one"))
            return false
        Find.same(grid.contentY, 0, "place on the new sheet")
        Find.same(Find.named(body, "other").enabled, true, "way to other sheets again")
        body.select("C4")
        menu = openList()[1].openMenu()
    }

    function severalSheets() {
        if (!Find.named(menu, "rename").visible)
            return false
        Find.same(Find.named(menu, "delete").visible, true, "way to delete one of several sheets")
        pageStack.pop()
    }

    function renaming() {
        choose(1, "rename")
        Find.same(opened.length, 2, "pages open while renaming")
        Find.same(upper.acceptDestination, root, "page after renaming")
        Find.same(upper.acceptDestinationAction, PageStackAction.Pop, "way back after renaming")
    }

    function checkedNames() {
        var field = Find.named(upper, "name")
        Find.same(field.text, "Sheet1", "name to change")
        Find.same(field.maximumLength, 31, "longest name")
        Find.same(field.selectedText + Qt.colorEqual(field.cursorColor, "transparent"), "Sheet1true", "old name ready to be typed over")
        field.deselect()
        Find.same(Qt.colorEqual(field.cursorColor, Theme.primaryColor), true, "caret in the name")
        var before = field.text;
        [["", false, false], ["Rows", false, true], ["a:b", false, true], ["Notes", true, false]].forEach(function(entry) {
            field.text = entry[0]
            Find.same(upper.canAccept, entry[1], "taking the name '" + entry[0] + "'")
            Find.same(field.errorHighlight, entry[2], "warning about the name '" + entry[0] + "'")
        })
        field.text = "Rows"
        var taken = field.description
        field.text = "a:b"
        Find.same(taken !== field.description && taken !== "", true, "own words for a name that is taken")
        field.text = " " + before + " "
        upper.accepted()
        Find.same(file.working, false, "work after the name was left as it was")
        field.text = " Notes "
        upper.accepted()
        pageStack.pop()
        pageStack.pop()
    }

    function renamed() {
        if (!shown("Budget,Notes,Rows", 1, "after renaming"))
            return false
        body.wait(file.undo())
    }

    function undone() {
        if (!shown("Budget,Sheet1,Rows", 1, "after taking the name back"))
            return false
        body.wait(file.undo())
    }

    function undoneTwice() {
        if (!shown("Budget,Rows", 1, "after taking the new sheet back"))
            return false
        body.wait(file.redo())
    }

    function addedAgain() {
        if (!shown("Budget,Sheet1,Rows", 1, "after adding it again"))
            return false
        openList()[2].clicked(null)
        Find.same(opened.length, 0, "pages open after choosing a sheet")
        Find.same(body.page, 2, "sheet chosen in the list")
        grid.contentY = 200
        openList()[2].clicked(null)
        Find.same(grid.contentY, 200, "place after choosing the sheet shown")
    }

    function wentThere() {
        body.type("B2")
        Find.named(body, "field").press("5")
        body.commit()
        body.drop()
        motion.arrive()
        grid.contentY = 210
        choose(1, "delete")
        Find.same(body.mode, "", "cell behind the list")
    }

    function typedOnOther() {
        if (!shown("Budget,Rows", 1, "after deleting the one before"))
            return false
        Find.same(file.pageName(body.page), "Rows", "sheet still shown")
        Find.same(grid.contentY, 210, "place on the sheet still shown")
        Find.same(file.beside(1, "B1", 1, 0), "B2", "cells of the sheet")
        Find.same(body.inputOf("B2"), "5", "value typed before deleting another sheet")
        body.wait(file.undo())
    }

    function deletedOther() {
        if (!shown("Budget,Sheet1,Rows", 1, "after bringing a sheet back"))
            return false
        openList()[2].clicked(null)
        Find.same(Find.named(body, "header").description, "Rows", "name of the chosen sheet under the title")
        Find.same(Find.named(body, "header").children[0]._descriptionLabel.textFormat, Text.PlainText, "a name is no markup")
        choose(2, "delete")
    }

    function backAfterUndo() {
        if (!shown("Budget,Sheet1", 1, "after deleting the last"))
            return false
        body.wait(file.undo())
    }

    function deletedShown() {
        if (!shown("Budget,Sheet1,Rows", 2, "after bringing the last back"))
            return false
        body.show(0)
        choose(2, "delete")
        motion.arrive()
        grid.contentY = 120
    }

    function deletedUnseen() {
        if (!shown("Budget,Sheet1", 0, "after deleting one further on"))
            return false
        Find.same(grid.contentY, 120, "place on the sheet that stayed")
        body.wait(file.undo())
    }

    function deletedFirst() {
        if (!shown("Budget,Sheet1,Rows", 2, "after bringing back one further on"))
            return false
        body.show(0)
        choose(0, "delete")
    }

    function deletedLast() {
        if (!shown("Sheet1,Rows", 0, "after deleting the first"))
            return false
        choose(1, "delete")
    }

    function menuItemsLeft() {
        if (!shown("Sheet1", 0, "after deleting all but one"))
            return false
        Find.same(Find.named(body, "header").description, "", "name of the only sheet under the title")
        menu = openList()[0].openMenu()
    }

    function onlySheet() {
        if (!Find.named(menu, "rename").visible)
            return false
        Find.same(Find.named(menu, "delete").visible, false, "way to delete the only sheet")
    }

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
