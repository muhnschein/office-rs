// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    readonly property var parts: ({
        text: ["cut", "copy", "paste", "bold", "italic", "underline", "color", "style", "size", "font", "more"],
        slide: ["type", "cut", "copy", "paste", "bold", "italic", "color", "align", "size", "font", "background", "more"],
        sheet: ["cut", "copy", "paste", "clear", "colour", "open-number", "open-border", "open-more"]
    })

    function places(tools, names) {
        return names.map(function(name) {
            var part = Find.named(tools, name)
            var at = part.mapToItem(tools, 0, 0)
            return { name: name, left: at.x, right: at.x + part.width, middle: Math.round(at.y + part.height / 2) }
        }).sort(function(a, b) { return a.middle - b.middle || a.left - b.left })
    }

    function lines(tools, names) {
        var middles = {}
        places(tools, names).forEach(function(place) { middles[place.middle] = true })
        return Object.keys(middles).length
    }

    function check(kind, upright, turned, before) {
        var names = parts[kind]
        Find.same(lines(upright, names) + " " + lines(turned, names), before + " 1", "lines of tools for a " + kind + ", upright and turned")
        Find.same(turned.height <= upright.height / 2, true, "height of the tools for a " + kind + " on a turned phone (" + turned.height + ")")
        var end = 0
        places(turned, names).forEach(function(place) {
            Find.same(place.right > place.left && place.left >= end - 1, true, place.name + " beside the tool before it, " + kind)
            end = place.right
        })
        Find.same(end <= turned.width + 1, true, "last tool for a " + kind + " on the screen")
    }

    Component.onCompleted: {
        check("text", text, turnedText, 3)
        check("slide", slide, turnedSlide, 3)
        check("sheet", sheet, turnedSheet, 2)
        turnedSheet.open = "number"
        Find.same(Find.named(turnedSheet, "back").visible && turnedSheet.height > 2 * Theme.itemSizeSmall, true, "a list for cells keeps its title when turned")
        reachedEnd = true
    }

    TextTools {
        id: text

        width: 540
        height: implicitHeight
        editing: true
    }
    TextTools {
        id: turnedText

        width: 1140
        height: implicitHeight
        editing: true
        wide: true
    }
    SlideTools {
        id: slide

        width: 540
    }
    SlideTools {
        id: turnedSlide

        width: 1140
        wide: true
    }
    SheetTools {
        id: sheet

        width: 540
        first: "B4"
        last: "D8"
    }
    SheetTools {
        id: turnedSheet

        width: 1140
        wide: true
        first: "B4"
        last: "D8"
    }
}
