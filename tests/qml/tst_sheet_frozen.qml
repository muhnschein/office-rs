// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import QtTest 1.0
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property Item more
    property var pageStack: ({
        panelSize: 0,
        push: function(url, properties) {
            root.more = Qt.createComponent(url).createObject(root, properties)
            return root.more
        },
        pop: function() { root.more = null }
    })
    property int changes
    property int sent
    property var steps: [
        plain, freezing, frozen, unpainted, scrolledDown, scrolledBoth, touching, fingerDown, tappedRow, restingParts,
        typedMeanwhile, fadingOut, fadingIn, shownAgain, tappedColumn, heldCorner, gapInside, gapClosing, besideTheGap, lockedCell, pinching, tooLarge,
        pulledDown, pulledAside, listOfSheets, turned, unfreezing, unfrozen, takenBack, rowsAdded, rowsGone, otherSheet, firstCell, refused,
        deepCell, wideCell, oneRow, rowsOnly, firstSheetAgain, merged, acrossTheEdge, heldAcross, downOverTheEdge, openInMiddle, belowTheGap, startOfMerge, deepRow
    ]
    property SheetBody body: budget
    readonly property var file: body.document
    readonly property var grid: Find.named(body, "grid")
    readonly property var panes: Find.named(body, "panes")
    readonly property var motion: Find.named(body, "motion")
    readonly property var letters: Find.named(body, "letters")
    readonly property var numbers: Find.named(body, "numbers")
    readonly property var parts: ["frozenRows", "frozenColumns", "frozenCorner"].map(function(name) {
        return Find.named(panes, name)
    })

    function near(found, wanted, what) {
        Find.same(Math.abs(found - wanted) < 1, true, what + " (" + found + ", expected " + wanted + ")")
    }

    function areaOf(name) {
        return file.block(body.page, name, name).area
    }

    function label(item, text) {
        for (var i = 0; i < item.children.length; ++i) {
            var child = item.children[i]
            var found = (child.line && child.visible || child.wide) && child.text === text ? child : label(child, text)
            if (found)
                return found
        }
        return null
    }

    function loaded() {
        return parts.filter(function(part) { return part.item !== null }).length
    }

    function seen() {
        return parts.map(function(part) { return part.visible ? "1" : "0" }).join("")
    }

    function painted() {
        parts.forEach(function(part) {
            if (part.item && !part.item.resting)
                part.item.filled = true
        })
    }

    function settled() {
        motion.arrive()
        painted()
        return parts.every(function(part) { return part.awake ? part.opacity === 1 : part.opacity === 0 })
    }

    function scrollTo(x, y) {
        motion.arrive()
        grid.contentX = x
        grid.contentY = y
        painted()
    }

    function middle(name) {
        var area = areaOf(name)
        return Qt.point((area.x + area.width / 2) * body.zoom, (area.y + area.height / 2) * body.zoom)
    }

    function tapSeen(name, x, y, how) {
        how(grid.contentX + middle(name).x - x, grid.contentY + middle(name).y - y)
    }

    function cellSeen(px, py) {
        return body.nameAt(grid.contentX + px, grid.contentY + py)
    }

    function use(name) {
        Find.named(body, "open-more").clicked(null)
        Find.named(more, name).clicked(null)
    }

    function watch(item, names) {
        names.forEach(function(name) { item[name + "Changed"].connect(function() { root.changes += 1 }) })
    }

    function plain() {
        if (!file.revision)
            return false
        Find.same(loaded() + " " + panes.there, "0 false", "views and panes of a sheet that has none")
        Find.same(Find.named(panes, "frozenRowsEdge").visible, false, "line across a sheet without panes")
        grid.contentY = 300
        Find.same(seen() + panes.rowsTaken, "0000", "room taken by panes that are not there")
        grid.contentY = 0
        body.select("B3")
    }

    function freezing() {
        Find.named(body, "open-more").clicked(null)
        Find.same(more.cell + " " + more.frozen, "B3 false", "what the page More is told")
        Find.same(Find.named(Find.named(more, "freezePanes"), "name").text, "Freeze panes", "words to freeze")
        Find.same(Find.named(more, "unfreezePanes"), null, "row to unfreeze what is not frozen")
        motion.arrive()
        grid.contentX = 50
        grid.contentY = 100
        Find.named(more, "freezePanes").clicked(null)
        Find.same(body.mode, "", "selection after freezing")
    }

    function edge(name) {
        return Find.named(panes, name)
    }

    function frozen() {
        if (file.working || edge("frozenRowsEdge").opacity < 1)
            return false
        motion.arrive()
        Find.same(grid.contentX + " " + grid.contentY, "0 0", "place that shows the cell next to the new panes")
        Find.same(panes.size.width + " " + panes.size.height, areaOf("B3").x + " " + areaOf("B3").y, "size of the panes")
        Find.same(file.canUndo, true, "undo after freezing")
        Find.same(loaded() + " " + seen(), "3 000", "panes before scrolling")
        Find.same(parts.every(function(part) { return part.item.resting }), true, "panes at rest before scrolling")
        var below = edge("frozenRowsEdge")
        var beside = edge("frozenColumnsEdge")
        near(below.y + below.height, areaOf("B3").y * body.zoom, "place of the line below the rows")
        near(beside.x + beside.width, areaOf("B3").x * body.zoom, "place of the line beside the columns")
        Find.same(below.x + " " + below.width + " " + beside.y + " " + beside.height, "0 " + grid.width + " 0 " + grid.height, "length of the lines")
        Find.same(numbers.mapToItem(grid, 0, 0).y, 0, "top of the row numbers before scrolling")
        var ink = Theme.colorScheme === Theme.DarkOnLight ? Theme.highlightColor : Theme.highlightDimmerColor
        Find.same(below.color.toString() + beside.color, ink.toString() + ink, "colour of the lines")
    }

    function unpainted() {
        grid.contentY = 400
        Find.same(parts[0].item.resting + " " + parts[1].item.resting, "false true", "panes at rest after scrolling down")
        Find.same(seen() + " " + panes.rowsTaken, "000 0", "frozen rows before they are painted")
        Find.same(cellSeen(300, middle("A2").y) !== "B2", true, "cell under a touch before the frozen rows are painted")
        painted()
        Find.same(seen() + " " + (panes.rowsTaken > 0), "100 true", "frozen rows as soon as they are painted")
        grid.contentX = 150
        parts[1].item.filled = true
        Find.same(seen() + " " + panes.columnsTaken, "100 0", "frozen columns before the corner is painted")
    }

    function checkLabels() {
        var high = Math.round(areaOf("B3").y * body.zoom)
        var row = file.rows(0, (grid.contentY + high) / body.zoom + 60, (grid.contentY + high) / body.zoom + 60)[0]
        var shown = label(numbers, row.name)
        near(shown.mapToItem(grid, 0, shown.height / 2).y, (row.start + row.size / 2) * body.zoom - grid.contentY,
             "number of row " + row.name)
        near(numbers.mapToItem(grid, 0, 0).y, high, "top of the scrolling row numbers")
        var strip = Find.named(panes, "frozenNumbers")
        shown = label(strip, "2")
        near(shown.mapToItem(grid, 0, shown.height / 2).y, middle("A2").y, "number of a frozen row")
        near(strip.height, high, "height of the frozen row numbers")
        Find.same(strip.mapToItem(numbers, 0, 0).x, 0, "place of the frozen row numbers")
        Find.same(texts(strip), 2, "numbers made for two frozen rows")
        Find.same(slots(strip).length, 3, "stretches of the sheet kept for two frozen rows")
    }

    function slots(item) {
        var found = item.lines !== undefined && item.made !== undefined ? [item] : []
        for (var i = 0; i < item.children.length; ++i)
            found = found.concat(slots(item.children[i]))
        return found
    }

    function texts(item) {
        var count = item.line !== undefined && item.text !== undefined ? 1 : 0
        for (var i = 0; i < item.children.length; ++i)
            count += texts(item.children[i])
        return count
    }

    function checkLetters() {
        var wide = Math.round(areaOf("B3").x * body.zoom)
        var shown = label(letters, "C")
        near(shown.mapToItem(grid, shown.width / 2, 0).x, middle("C2").x - grid.contentX, "letter of a column")
        near(letters.mapToItem(grid, 0, 0).x, wide, "left side of the scrolling letters")
        shown = label(Find.named(panes, "frozenLetters"), "A")
        near(shown.mapToItem(grid, shown.width / 2, 0).x, middle("A2").x, "letter of a frozen column")
        Find.same(Find.named(panes, "frozenLetters").mapToItem(letters, 0, 0).y, 0, "place of the frozen letters")
    }

    function scrolledDown() {
        scrollTo(0, 400)
        Find.same(seen(), "100", "panes after scrolling down")
        Find.same(parts[0].item.viewY + " " + parts[0].item.page, "0 0", "place the frozen rows show")
        near(parts[0].height, areaOf("B3").y * body.zoom, "height of the frozen rows")
        Find.same(parts[0].width, grid.width, "width of the frozen rows")
        checkLabels()
        Find.same(letters.mapToItem(grid, 0, 0).x, 0, "left side of the letters before scrolling aside")
    }

    function scrolledBoth() {
        scrollTo(150, 400)
        Find.same(seen(), "111", "panes after scrolling both ways")
        Find.same([parts[0].item.viewX - parts[0].x, parts[0].item.viewY, parts[1].item.viewX, parts[1].item.viewY - parts[1].y,
                   parts[2].item.viewX, parts[2].item.viewY].join(" "), "150 0 0 400 0 0", "places the panes show")
        var main = Find.named(body, "view").parent
        Find.same([main.x - grid.x, main.y - grid.y, parts[0].x, parts[1].y].join(" "),
                  [parts[2].width, parts[2].height, parts[2].width, parts[2].height].join(" "), "parts that lie beside each other")
        Find.same(main.viewX - parts[2].width + " " + (main.viewY - parts[2].height), "150 400", "place the scrolling part shows")
        Find.same(parts.map(function(part) {
            var view = Find.named(part.item, "view")
            return (view.stillAcross ? "x" : "") + (view.stillDown ? "y" : "")
        }).join(" "), "y x xy", "ways the panes never scroll")
        near(parts[1].width, areaOf("B3").x * body.zoom, "width of the frozen columns")
        Find.same(parts[1].y + parts[1].height + " " + parts[2].height, grid.height + " " + parts[0].height, "heights beside the rows")
        checkLabels()
        checkLetters()
    }

    function touching() {
        var row = file.rows(0, (grid.contentY + 300) / body.zoom, (grid.contentY + 300) / body.zoom)[0].name
        var column = file.columns(0, (grid.contentX + 300) / body.zoom, (grid.contentX + 300) / body.zoom)[0].name
        Find.same(cellSeen(middle("A2").x, middle("A2").y), "A2", "cell in the corner")
        Find.same(cellSeen(300, middle("A2").y), column + "2", "cell in the frozen rows")
        Find.same(cellSeen(middle("A2").x, 300), "A" + row, "cell in the frozen columns")
        Find.same(cellSeen(300, 300), column + row, "cell in the scrolling part")
        var x = (grid.contentX + parts[2].width + 1) / body.zoom
        var y = (grid.contentY + parts[2].height + 1) / body.zoom
        Find.same(cellSeen(parts[2].width + 1, parts[2].height + 1), file.columns(0, x, x)[0].name + file.rows(0, y, y)[0].name,
                  "cell beside the corner")
        Find.same(cellSeen(parts[2].width - 1, parts[2].height - 1), "A2", "last cell in the corner")
    }

    function press(name) {
        var spot = Qt.point(grid.contentX + middle(name).x, grid.contentY + middle(name).y)
        finger.mousePress(Find.named(body, "touch"), spot.x, spot.y, Qt.LeftButton, Qt.NoModifier, -1)
        return spot
    }

    function lift(spot) {
        finger.mouseRelease(Find.named(body, "touch"), spot.x, spot.y, Qt.LeftButton, Qt.NoModifier, -1)
    }

    function fingerDown() {
        scrollTo(0, 0)
        Find.same(parts[0].item.resting, true, "panes at rest back at the start")
        var spot = press("B4")
        Find.same(parts[0].item.resting + seen() + panes.rowsTaken, "false0000", "panes painted ahead under a finger")
        Find.named(body, "pinch").active = true
        Find.same(parts[0].item.resting, true, "panes at rest while two fingers zoom at the start")
        Find.named(body, "pinch").active = false
        lift(spot)
        Find.same(parts[0].item.resting + body.cell, "trueB4", "panes at rest after a tap")
        body.drop()
        motion.arrive()
    }

    function tappedRow() {
        if (!settled())
            return false
        scrollTo(240, 400)
        var before = middle("C2").y
        var spot = Qt.point(middle("C2").x, grid.contentY + before)
        finger.mousePress(Find.named(body, "touch"), spot.x, spot.y, Qt.LeftButton, Qt.NoModifier, -1)
        lift(spot)
        Find.same(body.typing + " " + body.cell, "true C2", "cell to type in after a tap on a frozen row")
        Find.same(panes.rowsTaken + panes.columnsTaken, 0, "room for panes while typing")
        motion.arrive()
        Find.same(grid.contentY, 0, "place of the sheet after a tap on a frozen row")
        Find.same(grid.contentX, 240, "place aside after a tap on a frozen row")
        near(middle("C2").y - grid.contentY, before, "place of the tapped cell")
    }

    function restingParts() {
        if (!settled())
            return false
        Find.same(seen(), "000", "panes while typing")
        Find.same(parts.every(function(part) { return part.item.resting }), true, "panes at rest while typing")
        parts.forEach(function(part) {
            watch(part, ["width", "height", "visible", "opacity"])
            watch(part.item, ["zoom", "zooming", "viewX", "viewY", "gapAt", "gapSize", "revision", "page"])
        });
        ["frozenNumbers", "frozenLetters"].forEach(function(name) {
            watch(Find.named(panes, name), ["zoom", "width", "height", "linesBetween", "first", "last"])
            slots(Find.named(panes, name)).forEach(function(slot) { watch(slot, ["lines"]) })
        })
        watch(panes, ["zoom", "viewX", "viewY"])
    }

    function typedMeanwhile() {
        if (sent === 0) {
            sent = file.revision
            file.changeCell(0, "A9", "typed meanwhile")
            return false
        }
        if (file.working || file.revision === sent)
            return false
        body.zoom = body.plainZoom * 0.7
        grid.contentX = 100
        grid.contentY = 500
        motion.arrive()
        body.zoom = body.plainZoom
        Find.same(changes, 0, "changes of the panes while a cell is open")
        Find.same(parts[0].item.revision < file.revision, true, "panes that don't know the newest cells yet")
        body.drop()
        Find.same(changes > 0, true, "changes counted once they are wanted")
        Find.same(parts[0].item.revision, file.revision, "cells the panes show afterwards")
    }

    function fadingOut() {
        scrollTo(150, 400)
        if (!settled())
            return false
        body.select("C12")
    }

    function fadingIn() {
        if (parts[0].opacity > 0)
            return false
        body.drop()
        scrollTo(150, 400)
        Find.same(parts[0].opacity < 0.5, true, "frozen rows that only begin to show")
        Find.same(cellSeen(300, middle("A2").y) !== "B2" && panes.rowsTaken === 0, true, "touch while the rows hardly show")
    }

    function shownAgain() {
        if (parts[0].opacity < 1)
            return false
        Find.same(cellSeen(300, middle("A2").y), "B2", "touch once the rows show")
    }

    function tappedColumn() {
        if (!settled())
            return false
        scrollTo(150, 400)
        var row = file.rows(0, 700 / body.zoom, 700 / body.zoom)[0].name
        tapSeen("A" + row, 0, 400, body.tap)
        Find.same(body.cell, "A" + row, "cell to type in after a tap on a frozen column")
        Find.same(grid.contentX, 0, "place aside after a tap on a frozen column")
        motion.arrive()
        Find.same(middle(body.cell).y > grid.contentY && motion.at + motion.size <= grid.contentY + motion.room, true,
                  "tapped cell and its field in sight")
        Find.same(grid.contentY > 0, true, "place down after a tap on a frozen column")
        body.drop()
    }

    function heldCorner() {
        if (!settled())
            return false
        motion.reset()
        scrollTo(150, 400)
        if (!settled())
            return false
        tapSeen("A2", 0, 0, body.hold)
        Find.same(body.selecting + " " + body.block.name, "true A2", "cell held in the corner")
        Find.same(grid.contentX + " " + grid.contentY, "0 0", "place of the sheet after holding the corner")
        body.drop()
    }

    function gapInside() {
        if (!settled())
            return false
        motion.reset()
        grid.contentY = 400
        body.type("B12")
        motion.arrive()
        Find.same(motion.open + " " + panes.rowsTaken, "true 0", "gap and frozen rows")
        near(label(numbers, "13").mapToItem(grid, 0, label(numbers, "13").height / 2).y,
             middle("B13").y + motion.size - grid.contentY, "number of the row below the gap")
        body.drop()
        grid.contentX = 150
        Find.same(parts[1].item.gapSize + " " + parts[1].item.gapAt, motion.size + " " + motion.at, "gap in the frozen columns")
        Find.same(motion.size > 0, true, "gap that closes")
    }

    function gapClosing() {
        if (!settled())
            return false
        motion.reset()
        scrollTo(150, 700)
        if (!settled())
            return false
        motion.fullSize = 150
        motion.openAt(900)
        motion.arrive()
        motion.close()
        Find.same(motion.moving, true, "gap that still closes")
        tapSeen("B1", 0, 0, body.tap)
        Find.same(body.cell, "A1", "heading tapped while the gap closes")
        motion.arrive()
        near(motion.at, under("A1"), "gap below a heading tapped while another closes")
        Find.same(grid.contentY, 0, "place of a heading tapped while the gap closes")
        body.drop()
        motion.reset()
    }

    function under(name) {
        return (areaOf(name).y + areaOf(name).height) * body.zoom
    }

    function besideTheGap() {
        motion.arrive()
        scrollTo(150, 400)
        if (!settled())
            return false
        Find.same(motion.size + seen(), "0111", "panes after typing")
    }

    function lockedCell() {
        grid.contentX = 60
        Find.same(cellSeen(middle("B2").x - 60, middle("B2").y), "B2", "protected heading")
        tapSeen("B2", 60, 0, body.tap)
        Find.same(body.mode + grid.contentX + " " + grid.contentY, "60 400", "sheet after a tap on a protected heading")
    }

    function pinching() {
        Find.named(body, "pinch").active = true
        body.zoom = body.plainZoom * 0.8
        near(parts[0].height, areaOf("B3").y * body.zoom, "height of the frozen rows while pinching")
        near(parts[0].item.zoom, body.zoom, "zoom of the frozen rows")
        Find.same(parts[0].item.zooming, true, "frozen rows stretched while pinching")
        checkLabels()
        checkLetters()
    }

    function tooLarge() {
        body.zoom = body.plainZoom * 3
        Find.same(areaOf("B3").x * body.zoom > 0.6 * grid.width, true, "columns wide enough for this test")
        Find.same(panes.columnsTaken, 0, "room for frozen columns that would fill the screen")
        Find.same(panes.rowsTaken > 0, true, "rows still frozen beside them")
        Find.same(parts[1].width <= 0.6 * body.width, true, "size of the view of large columns")
        grid.contentX = areaOf("C3").x * body.zoom
        Find.same(cellSeen(10, 300).charAt(0), "C", "column under a touch where the frozen one was")
        body.zoom = body.plainZoom
        Find.named(body, "pinch").active = false
        painted()
        if (!settled())
            return false
        Find.same(panes.columnsTaken > 0, true, "frozen columns once they fit again")
    }

    function pulledDown() {
        scrollTo(150, -60)
        Find.same(seen() + panes.rowsTaken, "0100", "panes while the menu is pulled down")
        var line = edge("frozenRowsEdge")
        near(line.y + line.height, areaOf("B3").y * body.zoom + 60, "line while the menu is pulled down")
        Find.same(edge("frozenColumnsEdge").y + " " + edge("frozenColumnsEdge").height, "60 " + (grid.height - 60),
                  "line beside the columns below the pulled menu")
        scrollTo(0, -60)
        Find.same(cellSeen(middle("B2").x, middle("B2").y + 60), "B2", "cell while the menu is pulled down")
    }

    function pulledAside() {
        scrollTo(-40, 400)
        Find.same(edge("frozenRowsEdge").x + " " + edge("frozenRowsEdge").width, "40 " + (grid.width - 40), "line in a sheet pulled to the right")
        var end = grid.contentWidth - 200
        scrollTo(end, 400)
        near(edge("frozenRowsEdge").width, 200, "line in a sheet pulled to the left")
        scrollTo(0, 400)
    }

    function listOfSheets() {
        var before = panes.roomDown
        var sheets = Find.named(body, "sheets")
        sheets.height = sheets.contentHeight + 500
        Find.same(panes.roomDown + " " + (panes.rowsTaken > 0), before + " true", "frozen rows under an open list of sheets")
        near(panes.roomDown, body.height - sheets.parent.children[0].height - sheets.contentHeight - letters.height, "room for the panes")
        sheets.height = sheets.contentHeight
    }

    function turned() {
        if (body.width === 540) {
            body.turned = true
            body.width = 960
            body.height = 540
        }
        scrollTo(150, 400)
        if (!settled())
            return false
        Find.same(seen() + " " + parts[0].width + " " + parts[1].height, "111 " + (grid.width - parts[2].width) + " " + (grid.height - parts[2].height), "panes in landscape")
        checkLabels()
        checkLetters()
        tapSeen("C2", 150, 0, body.tap)
        motion.arrive()
        Find.same(body.cell + " " + grid.contentY + " " + (motion.at + motion.size <= grid.contentY + motion.room), "C2 0 true",
                  "heading tapped in landscape")
        body.drop()
        body.turned = false
        body.width = 540
        body.height = 960
    }

    function unfreezing() {
        if (!settled())
            return false
        body.select("B5")
        Find.named(body, "open-more").clicked(null)
        Find.same(Find.named(Find.named(more, "unfreezePanes"), "name").text, "Unfreeze panes", "words to unfreeze")
        Find.same(Find.named(more, "freezePanes"), null, "row to freeze what is frozen")
        more.destroy()
        use("unfreezePanes")
        Find.same(body.mode, "", "selection after unfreezing")
    }

    function unfrozen() {
        if (file.working)
            return false
        motion.arrive()
        grid.contentY = 400
        Find.same(loaded() + " " + seen() + panes.rowsTaken + " " + panes.there, "0 0000 false", "panes after unfreezing")
        body.wait(file.undo())
    }

    function takenBack() {
        if (file.working)
            return false
        scrollTo(0, 400)
        if (!settled())
            return false
        Find.same(seen() + " " + panes.size.height, "100 " + areaOf("B3").y, "panes after undo")
        sent = 0
    }

    function rowsAdded() {
        if (sent === 0) {
            body.select("A1")
            use("insertRows")
            sent = body.blockedBy
        }
        if (body.blocked)
            return false
        Find.same(panes.size.height, areaOf("B4").y, "frozen part after adding a row in it")
        body.wait(file.undo())
    }

    function rowsGone() {
        if (body.blocked)
            return false
        Find.same(panes.size.height, areaOf("B3").y, "frozen part after undo")
    }

    function otherSheet() {
        if (body.blocked)
            return false
        body.show(1)
        Find.same(loaded() + " " + panes.there, "0 false", "panes of another sheet")
    }

    function firstCell() {
        body.select("A1")
        use("freezePanes")
    }

    function refused() {
        if (file.working)
            return false
        Find.same(panes.there, false, "panes after freezing at the first cell")
    }

    function deepCell() {
        var before = file.lastStep
        body.select("A200")
        use("freezePanes")
        Find.same(file.working + " " + body.selecting + " " + file.lastStep, "false true " + before, "freezing more rows than fit")
        Find.same(panes.fits(areaOf("A200")) + " " + panes.fits(areaOf("A3")), "false true", "rows that fit")
    }

    function wideCell() {
        body.select("F1")
        use("freezePanes")
        Find.same(file.working + " " + panes.there, "false false", "freezing more columns than fit")
    }

    function oneRow() {
        body.select("A2")
        use("freezePanes")
        Find.same(file.working, true, "freezing one row")
    }

    function rowsOnly() {
        if (file.working)
            return false
        scrollTo(100, 4000)
        if (!settled())
            return false
        Find.same(loaded() + " " + seen(), "1 100", "panes of a sheet with one frozen row")
        Find.same(cellSeen(60, 5), "B1", "cell in the only frozen row")
    }

    function firstSheetAgain() {
        body.show(0)
        Find.same(panes.size.height > areaOf("A1").height, true, "panes of the first sheet after a look at the other")
    }

    function merged() {
        body = withMerges
        if (!file.revision)
            return false
        Find.same(panes.size.width + " " + panes.size.height, areaOf("B1").x + " " + areaOf("A2").y, "panes of a file")
        scrollTo(400, 30)
        if (!settled())
            return false
        Find.same(seen(), "111", "panes of a file after scrolling")
    }

    function acrossTheEdge() {
        if (!settled())
            return false
        var x = grid.contentX
        body.tap(middle("F6").x, middle("A5").y)
        Find.same(body.cell, "A5", "cell that begins in the frozen column")
        Find.same(grid.contentX, x, "place aside after a tap on the scrolling part of a cell")
        motion.arrive()
        body.width = 500
        Find.same(grid.contentX > 0, true, "place aside once the sheet gets narrower")
        body.width = 540
        body.drop()
        motion.arrive()
    }

    function heldAcross() {
        scrollTo(400, 30)
        if (!settled())
            return false
        body.hold(middle("F6").x, middle("A5").y)
        Find.same(body.block.name + " " + grid.contentX, "A5 400", "place aside after holding the scrolling part")
        body.drop()
    }

    function downOverTheEdge() {
        motion.arrive()
        scrollTo(1000, 1000)
        if (!settled())
            return false
        body.tap(middle("J45").x, middle("A30").y)
        motion.arrive()
        Find.same(body.cell + " " + (grid.contentY >= 1000), "J1 true", "place down after a tap on the scrolling part of a block")
        body.drop()
    }

    function openInMiddle() {
        body.type("I10")
    }

    function belowTheGap() {
        if (motion.lift !== 0)
            return false
        motion.arrive()
        grid.contentY = motion.at - 20
        var before = grid.contentY
        body.tap(middle("I12").x, middle("I12").y + motion.size)
        Find.same(body.cell + " " + grid.contentY, "I12 " + (before - motion.size), "place after a tap on a cell below the gap")
        body.type("I38")
        motion.arrive()
        grid.contentY = motion.at - 150
        before = grid.contentY
        body.tap(middle("J1").x, middle("A36").y)
        Find.same(body.cell + " " + grid.contentY, "J1 " + before, "place after a tap on a block that ends below the gap")
        body.drop()
    }

    function startOfMerge() {
        motion.arrive()
        scrollTo(400, 30)
        if (!settled())
            return false
        body.tap(400 + middle("A6").x, middle("A5").y)
        Find.same(body.cell + " " + grid.contentX, "A5 0", "place aside after a tap on the frozen part of a cell")
        body.drop()
        body.show(1)
    }

    function deepRow() {
        Find.same(panes.size.height, areaOf("A200").y, "height of 199 frozen rows")
        Find.same(loaded(), 0, "views for more rows than the screen can hold")
        scrollTo(0, 4000)
        Find.same(panes.rowsTaken + seen(), "0000", "sheet with too many frozen rows")
        near(numbers.mapToItem(grid, 0, 0).y, 0, "top of the row numbers beside too many frozen rows")
    }

    Window {
        width: 540
        height: 960

        SheetBody {
            id: budget

            width: 540
            height: 960
            document: Document {
                layoutWidth: 540
                path: Qt.resolvedUrl("../documents/budget.xlsx").toString().replace("file://", "")

                function isLocked(page, cell) {
                    return cell === "B2"
                }
            }
        }
        SheetBody {
            id: withMerges

            x: 1000
            width: 540
            height: 960
            document: Document {
                layoutWidth: 540
                path: Qt.resolvedUrl("../documents/frozen.xlsx").toString().replace("file://", "")
            }
        }
    }
    TestEvent {
        id: finger
    }
    Timer {
        interval: 20
        repeat: true
        running: !root.reachedEnd
        onTriggered: {
            while (root.steps.length > 0 && root.steps[0]() !== false)
                root.steps = root.steps.slice(1)
            root.reachedEnd = root.steps.length === 0
        }
    }
}
