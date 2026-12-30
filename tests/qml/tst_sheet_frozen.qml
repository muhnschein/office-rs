// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import QtTest 1.0
import Sailfish.Silica 1.0
import Kirjo 1.0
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
    property var steps: [
        plain, freezing, frozen, scrolledDown, scrolledBoth, touching, tappedRow, tappedColumn, heldCorner, gapInside,
        besideTheGap, lockedCell, pinching, tooLarge, pulledDown, unfreezing, unfrozen, takenBack, otherSheet, firstCell, refused,
        deepRow, deepRowShown, rowsOnly, rowsOnlyShown
    ]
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
            var found = child.line && child.text === text ? child : label(child, text)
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

    function settled() {
        motion.arrive()
        return parts.every(function(part) { return part.opacity === (body.mode === "" ? 1 : 0) })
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

    function plain() {
        if (!file.revision)
            return false
        Find.same(loaded() + " " + panes.there, "0 false", "views and panes of a sheet that has none")
        Find.same(Find.named(panes, "frozenRowsEdge").parent.opacity, 0, "line across a sheet without panes")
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
        Find.named(more, "freezePanes").clicked(null)
        Find.same(body.mode, "", "selection after freezing")
    }

    function frozen() {
        if (file.working || !settled())
            return false
        Find.same(panes.size.width + " " + panes.size.height, areaOf("B3").x + " " + areaOf("B3").y, "size of the panes")
        Find.same(file.canUndo, true, "undo after freezing")
        Find.same(loaded() + " " + seen(), "3 000", "panes before scrolling")
        Find.same(Find.named(panes, "frozenRowsEdge").visible, true, "line below the frozen rows")
        var below = Find.named(panes, "frozenRowsEdge")
        var beside = Find.named(panes, "frozenColumnsEdge")
        near(below.y + below.height, areaOf("B3").y * body.zoom, "place of the line below the rows")
        near(beside.x + beside.width, areaOf("B3").x * body.zoom, "place of the line beside the columns")
        Find.same(numbers.mapToItem(grid, 0, 0).y, 0, "top of the row numbers before scrolling")
    }

    function checkLabels() {
        var high = Math.round(areaOf("B3").y * body.zoom)
        var row = file.rows(0, (grid.contentY + high) / body.zoom + 60, (grid.contentY + high) / body.zoom + 60)[0]
        var shown = label(numbers, row.name)
        near(shown.mapToItem(grid, 0, shown.height / 2).y, (row.start + row.size / 2) * body.zoom - grid.contentY,
             "number of row " + row.name)
        near(numbers.mapToItem(grid, 0, 0).y, high, "top of the scrolling row numbers")
        shown = label(Find.named(panes, "frozenNumbers"), "2")
        near(shown.mapToItem(grid, 0, shown.height / 2).y, middle("A2").y, "number of a frozen row")
        near(Find.named(panes, "frozenNumbers").height, high, "height of the frozen row numbers")
        Find.same(Find.named(panes, "frozenNumbers").mapToItem(numbers, 0, 0).x, 0, "place of the frozen row numbers")
    }

    function checkLetters() {
        var wide = Math.round(areaOf("B3").x * body.zoom)
        var shown = label(letters, "D")
        near(shown.mapToItem(grid, shown.width / 2, 0).x, middle("D2").x - grid.contentX, "letter of a column")
        near(letters.mapToItem(grid, 0, 0).x, wide, "left side of the scrolling letters")
        shown = label(Find.named(panes, "frozenLetters"), "A")
        near(shown.mapToItem(grid, shown.width / 2, 0).x, middle("A2").x, "letter of a frozen column")
        Find.same(Find.named(panes, "frozenLetters").mapToItem(letters, 0, 0).y, 0, "place of the frozen letters")
    }

    function scrolledDown() {
        grid.contentY = 400
        Find.same(seen(), "100", "panes after scrolling down")
        Find.same(parts[0].item.viewY + " " + parts[0].item.page, "0 0", "place the frozen rows show")
        near(parts[0].height, areaOf("B3").y * body.zoom, "height of the frozen rows")
        Find.same(parts[0].width, grid.width, "width of the frozen rows")
        checkLabels()
        Find.same(letters.mapToItem(grid, 0, 0).x, 0, "left side of the letters before scrolling aside")
    }

    function scrolledBoth() {
        grid.contentX = 150
        Find.same(seen(), "111", "panes after scrolling both ways")
        Find.same([parts[0].item.viewX, parts[1].item.viewX, parts[1].item.viewY, parts[2].item.viewX, parts[2].item.viewY].join(" "),
                  "150 0 400 0 0", "places the panes show")
        Find.same(parts.map(function(part) {
            var view = Find.named(part.item, "view")
            return (view.stillAcross ? "x" : "") + (view.stillDown ? "y" : "")
        }).join(" "), "y x xy", "ways the panes never scroll")
        near(parts[1].width, areaOf("B3").x * body.zoom, "width of the frozen columns")
        Find.same(parts[1].height + " " + parts[2].height, grid.height + " " + parts[0].height, "heights beside the rows")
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
        Find.same(cellSeen(parts[2].width + 1, parts[2].height + 1) !== "B3", true, "cell beside the corner")
    }

    function tappedRow() {
        var x = 240
        grid.contentX = x
        var before = middle("C2").y
        var spot = Qt.point(middle("C2").x, grid.contentY + before)
        finger.mousePress(Find.named(body, "touch"), spot.x, spot.y, Qt.LeftButton, Qt.NoModifier, -1)
        finger.mouseRelease(Find.named(body, "touch"), spot.x, spot.y, Qt.LeftButton, Qt.NoModifier, -1)
        Find.same(body.typing + " " + body.cell, "true C2", "cell to type in after a tap on a frozen row")
        Find.same(panes.rowsTaken + panes.columnsTaken, 0, "room for panes while typing")
        motion.arrive()
        Find.same(grid.contentY, 0, "place of the sheet after a tap on a frozen row")
        Find.same(grid.contentX, x, "place aside after a tap on a frozen row")
        near(middle("C2").y - grid.contentY, before, "place of the tapped cell")
    }

    function tappedColumn() {
        if (!settled())
            return false
        Find.same(seen(), "000", "panes while typing")
        body.drop()
        motion.reset()
        grid.contentX = 150
        grid.contentY = 400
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
        motion.reset()
        grid.contentX = 150
        grid.contentY = 400
        tapSeen("A1", 0, 0, body.hold)
        Find.same(body.selecting + " " + body.block.name, "true A1", "cell held in the corner")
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

    function besideTheGap() {
        if (!settled())
            return false
        grid.contentX = 150
        grid.contentY = 400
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
        Find.same(cellSeen(10, 300).charAt(0), "A", "column under a touch where they were")
        body.zoom = body.plainZoom
        Find.named(body, "pinch").active = false
        Find.same(panes.columnsTaken > 0, true, "frozen columns once they fit again")
    }

    function pulledDown() {
        grid.contentX = 0
        grid.contentY = -60
        Find.same(seen() + panes.rowsTaken, "0000", "panes while the menu is pulled down")
        var line = Find.named(panes, "frozenRowsEdge")
        near(line.y + line.height, areaOf("B3").y * body.zoom + 60, "line while the menu is pulled down")
        Find.same(cellSeen(middle("B2").x, middle("B2").y + 60), "B2", "cell while the menu is pulled down")
        grid.contentY = 0
    }

    function unfreezing() {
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
        if (file.working || !settled())
            return false
        Find.same(seen() + " " + panes.size.height, "100 " + areaOf("B3").y, "panes after undo")
    }

    function otherSheet() {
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
        body.select("A200")
        use("freezePanes")
    }

    function deepRow() {
        if (file.working)
            return false
        Find.same(panes.size.height, areaOf("A200").y, "height of 199 frozen rows")
        Find.same(loaded(), 0, "views for more rows than the screen can hold")
        grid.contentY = 4000
        Find.same(panes.rowsTaken + seen(), "0000", "sheet with too many frozen rows")
        near(numbers.mapToItem(grid, 0, 0).y, 0, "top of the row numbers beside too many frozen rows")
    }

    function deepRowShown() {
        body.select("A2")
        body.use("freezePanes", "A2")
    }

    function rowsOnly() {
        if (file.working || parts[0].opacity < 1)
            return false
        grid.contentX = 100
        Find.same(loaded() + " " + seen(), "1 100", "panes of a sheet with one frozen row")
        Find.same(cellSeen(60, 5), "B1", "cell in the only frozen row")
    }

    function rowsOnlyShown() {
        body.show(0)
        Find.same(panes.size.height, areaOf("B3").y, "panes of the first sheet after a look at the other")
    }

    Window {
        width: 540
        height: 960

        SheetBody {
            id: body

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
