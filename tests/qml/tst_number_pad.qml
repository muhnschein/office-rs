// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var heard: []
    property bool closing
    property int popped
    property string picked
    readonly property var order: ["letters", "SUM", "AVERAGE", "IF", "more", "7", "8", "9", "/", "(", "delete", "4", "5", "6", "*", ")", "%",
                                  "1", "2", "3", "-", ":", ",", "0", "decimal", "=", "+", "enter"]
    readonly property var pageStack: ({ pop: function() { root.popped += 1 } })

    function listen(text) {
        heard.push(text)
    }

    function middle(name) {
        var index = order.indexOf(name)
        var place = index - 5
        if (place < 0)
            return Qt.point((index + 0.5) * pad.width / 5, pad.wordHeight / 2)
        return Qt.point((place % 6 + 0.5) * pad.width / 6, pad.wordHeight + (Math.floor(place / 6) + 0.5) * pad.keyHeight)
    }

    function press(id, name) {
        pad.touch(id, middle(name).x, middle(name).y)
    }

    function slide(id, name) {
        pad.drag(id, middle(name).x, middle(name).y)
    }

    function heardSince() {
        var text = heard.join(" ")
        heard = []
        return text
    }

    function checkKeys() {
        Find.same(pad.fullSize > 0 && pad.fullSize <= 0.55 * height, true, "pad leaves room for the sheet")
        Find.same(pad.y + pad.height, height, "low edge of the pad")
        order.forEach(function(name) {
            press(1, name)
            pad.finish(1)
        })
        Find.same(heardSince(), "abc word:SUM word:AVERAGE word:IF more 7 8 9 / ( delete 4 5 6 * ) % 1 2 3 - : , 0 decimal = + enter",
                  "every key in turn")
        var shown = []
        for (var i = 1; i < order.length; ++i)
            shown.push(Find.named(Find.named(pad, "button" + i), "face").text)
        Find.same(shown.slice(4).join(" "), "7 8 9 ÷ (  4 5 6 × ) % 1 2 3 − : , 0 . = + ", "signs on the keys")
        Find.same(shown.slice(0, 3).join(" "), "SUM AVERAGE IF", "words on the keys")
        pad.touch(1, pad.width - 2, pad.height - 2)
        pad.finish(1)
        Find.same(heardSince(), "enter", "right half of the wide key")
        Find.same(pad.faces.decimal, ".", "decimal key")
        pad.decimal = ","
        Find.same(pad.faces.decimal, ",", "decimal key with a comma")
    }

    function checkFingers() {
        press(1, "1")
        press(2, "2")
        pad.finish(1)
        press(3, "3")
        pad.finish(3)
        pad.finish(2)
        Find.same(heardSince(), "1 2 3", "keys of overlapping fingers")
        press(1, "7")
        slide(1, "3")
        Find.same(pad.pressed.length, 0, "lit keys after the finger left")
        pad.finish(1)
        Find.same(heardSince(), "", "key left before the finger was lifted")
        press(1, "enter")
        pad.drop()
        pad.finish(1)
        Find.same(heardSince(), "", "key the system took the finger from")
        closing = true
        press(1, "enter")
        press(2, "delete")
        Find.same(pad.pressed.length, 0, "lit keys after a key closed the pad")
        pad.finish(1)
        pad.finish(2)
        Find.same(heardSince(), "enter", "keys after one closed the pad")
        closing = false
        pad.open = true
    }

    function checkBeside() {
        pad.beside = true
        Find.same([pad.x, pad.y, pad.width, pad.height].join(), [width / 2, 0, width / 2, height].join(), "place of the pad beside the sheet")
        press(1, "enter")
        pad.finish(1)
        Find.same(heardSince(), "enter", "low right key beside the sheet")
        pad.beside = false
    }

    function checkFunctions() {
        var list = Find.named(functions, "list")
        var search = Find.named(list, "search")
        Find.same(list.count, 3, "functions in the list")
        search.text = "  Av"
        Find.same(list.count, 1, "functions found")
        Find.named(list, "entry").clicked(null)
        Find.same(picked + " " + popped, "AVERAGE 1", "picked function and closed pages")
        search.text = "nothing"
        Find.same(list.count, 0, "functions found for a wrong name")
    }

    function step() {
        if (state === "" && pad.shown === 1) {
            checkKeys()
            checkFingers()
            checkBeside()
            checkFunctions()
            press(1, "delete")
            Find.same(pad.pause, 500, "time before the held key repeats")
            state = "held"
        } else if (state === "held" && heard.length >= 3) {
            Find.same(pad.pause, 80, "time between repeats")
            slide(1, "3")
            Find.same(pad.repeating, false, "repeats after the finger left")
            slide(1, "delete")
            var repeats = heard.length
            pad.finish(1)
            Find.same(heard.length, repeats, "keys heard after lifting a held key")
            Find.same(heardSince().replace(/delete ?/g, ""), "", "other keys heard while one was held")
            press(1, "delete")
            pad.open = false
            Find.same(pad.repeating, false, "repeats after the pad closed")
            Find.same(pad.pause, 500, "time before the next held key repeats")
            state = "closing"
        } else if (state === "closing" && !pad.visible) {
            Find.same(pad.height, 0, "height of the closed pad")
            reachedEnd = true
        }
    }

    width: 540
    height: 960

    NumberPad {
        id: pad

        roomWidth: root.width
        roomHeight: root.height
        open: true
        onKey: {
            root.listen(text)
            if (root.closing)
                open = false
        }
        onWord: root.listen("word:" + name)
        onLetters: root.listen("abc")
        onMore: root.listen("more")
    }
    FunctionPage {
        id: functions

        width: 540
        height: 960
        functions: [
            { name: "ABS", signature: "ABS(number)" },
            { name: "AVERAGE", signature: "AVERAGE(number1, …)" },
            { name: "SUM", signature: "SUM(number1, …)" }
        ]
        onPicked: root.picked = name
    }
    Timer {
        interval: 5
        repeat: true
        running: !root.reachedEnd
        onTriggered: root.step()
    }
}
