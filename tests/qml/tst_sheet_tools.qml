// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property string heard
    readonly property var colours: ["#FFF0A6", "#FFD9B0", "#FFC9CE", "#E3D0F7", "#C7E0FA", "#BDEBE6", "#CDEBB8", "#D9D9D9"]
    readonly property var formats: ({
        "General": "General", "0": "Whole number", "0.00": "2 decimals", "#,##0.00": "Thousands",
        "0%": "Percent", "m/d/yyyy": "Date", "@": "Text"
    })

    width: 540
    height: 960

    function checkFixed() {
        var whole = tools.fullHeight
        tools.fixed = true
        Find.same(!!Find.named(tools, "copy"), true, "copy in a sheet that can't be changed")
        Find.same(!!Find.named(tools, "cut") || !!Find.named(tools, "paste"), false, "changes in a sheet that can't be changed")
        Find.same(Find.named(tools, "open-more").visible, false, "more tools in a sheet that can't be changed")
        Find.same(tools.fullHeight < whole, true, "less room for fewer tools")
        tools.fixed = false
        Find.same(!!Find.named(tools, "cut"), true, "cut in a sheet that can be changed")
    }

    function press(area, name) {
        var button = Find.named(area, name)
        if (!button || !button.visible) {
            console.error("FAILED: no button " + name + " in sight")
            return
        }
        heard = ""
        button.clicked(null)
    }

    function choose(set, button, wanted) {
        press(tools, set)
        Find.same(heard, "", "tool used by opening " + set)
        Find.same(Find.named(tools, "copy").visible, false, "first set in sight behind " + set)
        press(tools, button)
        Find.same(heard, wanted, "tool of " + button)
        Find.same(Find.named(tools, "copy").visible, true, "first set back after " + button)
    }

    function checkTools() {
        ["cut", "copy", "paste", "clear"].forEach(function(name) {
            press(tools, name)
            Find.same(heard, name + "=", "tool of " + name)
        })
        for (var code in formats)
            choose("open-number", "number" + code, "number=" + code)
        colours.concat("none").forEach(function(colour) {
            choose("colour", colour === "none" ? "colournone" : colour, "colour=" + colour)
        });
        ["none", "all", "outside"].forEach(function(lines) {
            choose("open-border", "border" + lines, "border=" + lines)
        })
        press(tools, "open-more")
        Find.same(heard, "more", "signal of the button More")
        Find.same(Find.named(tools, "copy").visible, true, "first set in sight behind the page More")
    }

    function checkRow() {
        var spoken = ["Cut", "Copy", "Paste", "Clear", "Fill colour"]
        var reached = 0;
        ["cut", "copy", "paste", "clear", "colour"].forEach(function(name, index) {
            var button = Find.named(tools, name)
            Find.same(button.Accessible.name, spoken[index], "spoken name of " + name)
            Find.same(button.x >= reached, true, "place of " + name + " after the one before")
            Find.same(button.width >= Theme.itemSizeSmall && button.height >= Theme.itemSizeSmall, true, "room for a finger on " + name)
            reached = button.x + button.width
        })
        Find.same(reached <= tools.width, true, "one row of buttons in the gap")
    }

    function checkWidth() {
        var slider = Find.named(tools, "slider")
        Find.same(slider.visible, false, "slider on the first set")
        tools.pick("columnWidth", "")
        Find.same(Find.named(tools, "title").text, "Column width", "title of the width")
        Find.same(slider.visible, true, "slider of the width")
        Find.same(slider.value, 8.43, "width at the start")
        Find.same(slider.valueText, "8", "width in words")
        heard = ""
        slider.value = 30
        Find.same(heard, "", "tool used while the slider moves")
        slider.released(null)
        Find.same(heard, "columnWidth=" + slider.value, "tool used when the slider is let go")
        Find.same(slider.visible, true, "slider after a new width")
        tools.columnWidth = slider.value
        slider.released(null)
        Find.same(heard, "columnWidth=" + slider.value, "tool used for the width there is")
        tools.columnWidth = 75
        Find.same(slider.value + " " + slider.maximumValue, "75 75", "width changed by undo")
        tools.reset()
        tools.columnWidth = 8.43
    }

    function checkWaysBack() {
        ["open-number", "colour", "open-border"].forEach(function(set) {
            Find.same(Find.named(tools, "back").visible, false, "way back on the first set")
            press(tools, set)
            press(tools, "back")
            Find.same(heard, "", "tool used by going back from " + set)
            Find.same(Find.named(tools, "copy").visible, true, "first set after going back from " + set)
            press(tools, set)
            tools.reset()
            Find.same(Find.named(tools, "copy").visible, true, "first set after a reset from " + set)
        })
    }

    function checkTexts() {
        var title = Find.named(tools, "title")
        Find.same(title.text, "B4 to D8", "name of several cells")
        tools.last = "B4"
        Find.same(title.text, "B4", "name of one cell")
        tools.last = ""
        Find.same(title.text, "B4", "name of a cell without a last one")
        press(tools, "open-border")
        Find.same(title.text, "Border", "title of the borders")
        tools.reset()
        var look = Find.named(tools, "look")
        for (var code in formats) {
            tools.number = code
            Find.same(look.text, formats[code], "name of the format " + code)
        }
        tools.number = "0.000"
        Find.same(look.text, "Custom", "name of an unknown format")
    }

    function checkOffers() {
        tools.filled = false
        Find.same(Find.named(tools, "copy").enabled, false, "copy from empty cells")
        Find.same(Find.named(tools, "cut").enabled, false, "cut from empty cells")
        Find.same(Find.named(tools, "paste").enabled, true, "paste into empty cells")
        tools.filled = true
        tools.pasting = false
        Find.same(Find.named(tools, "copy").enabled, true, "copy with nothing to paste")
        Find.same(Find.named(tools, "cut").enabled, true, "cut with nothing to paste")
        Find.same(Find.named(tools, "paste").enabled, false, "paste with nothing to paste")
    }

    function checkHeights() {
        ["", "number", "colour", "border", "columnWidth"].forEach(function(set) {
            tools.open = set
            var share = tools.fullHeight * 110 / Theme.itemSizeMedium / 960
            Find.same(share > 0.1 && share <= 0.45, true, "share " + share + " of the screen for the set '" + set + "'")
        })
        tools.reset()
    }

    function light(part) {
        return part <= 0.03928 ? part / 12.92 : Math.pow((part + 0.055) / 1.055, 2.4)
    }

    function checkColours() {
        colours.forEach(function(colour) {
            var shown = Find.named(Find.named(tools, colour), "swatch").color
            Find.same(shown.toString().toUpperCase(), colour, "colour drawn for " + colour)
            var shine = 0.2126 * light(shown.r) + 0.7152 * light(shown.g) + 0.0722 * light(shown.b)
            Find.same((shine + 0.05) / 0.05 >= 7, true, "black text readable on " + shown)
        })
    }

    function checkStrip() {
        var undo = Find.named(strip, "undo")
        var redo = Find.named(strip, "redo")
        Find.same(strip.shown + " " + undo.enabled + " " + redo.enabled, "false false false", "undo and redo without a change")
        steps.canUndo = true
        Find.same(undo.enabled + " " + redo.visible, "true false", "undo and redo after a change")
        steps.canRedo = true
        Find.same(redo.visible, true, "redo once there is something to redo")
        steps.canUndo = false
        Find.same([undo.enabled, undo.opacity, undo.visible].join(" "), "false 0 true", "undo keeps its place without something to undo")
        steps.canUndo = true
        strip.blocked = true
        Find.same(undo.enabled + " " + redo.enabled, "false false", "undo and redo while the sheet is at work")
        strip.blocked = false
        press(strip, "undo")
        Find.same(heard, "used 7", "step of undo")
        press(strip, "redo")
        Find.same(heard, "used 8", "step of redo")
        strip.ready = function() { return false }
        press(strip, "undo")
        Find.same(heard, "", "undo while a formula has a mistake")
    }

    function checkSummary() {
        Find.same(Find.named(summary, "cells").text, "15 cells", "count of cells")
        summary.cells = 1
        Find.same(Find.named(summary, "cells").text, "1 cell", "count of one cell")
        Find.same(Find.named(summary, "sum").visible, false, "sum without numbers")
        summary.sum = "2 510.00"
        Find.same(Find.named(summary, "sum").visible, true, "sum of numbers")
        Find.same(Find.named(summary, "sumValue").text, "2 510.00", "value of the sum")
        Find.same(summary.height, Theme.itemSizeExtraSmall, "height of the summary")
    }

    SheetTools {
        id: tools

        first: "B4"
        last: "D8"
        filled: true
        pasting: true
        columnWidth: 8.43
        onTool: root.heard += name + "=" + value
        onMore: root.heard += "more"
    }
    QtObject {
        id: steps

        property bool canUndo
        property bool canRedo

        function undo() { return 7 }
        function redo() { return 8 }
    }
    EditStrip {
        id: strip

        document: steps
        onUsed: root.heard += "used " + step
    }
    SheetSummary {
        id: summary

        cells: 15
    }

    Component.onCompleted: {
        checkTools()
        checkRow()
        checkWidth()
        checkWaysBack()
        checkTexts()
        checkOffers()
        checkHeights()
        checkColours()
        checkStrip()
        checkSummary()
        checkFixed()
        reachedEnd = true
    }
}
