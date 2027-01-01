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
    readonly property var upright: ["SUM", "AVERAGE", "IF", "more", "1", "2", "3", "/", "(", "%", "4", "5", "6", "*", ")", ":",
                                    "7", "8", "9", "-", ",", "delete", "letters", "0", "decimal", "=", "+", "enter"]
    readonly property var lying: ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "+", "-", "*", "/", "=", "(", ")", ":", ",", "%",
                                  "letters", "SUM", "AVERAGE", "IF", "more", "decimal", "delete", "enter"]
    readonly property var pageStack: ({ pop: function() { root.popped += 1 } })

    function listen(text) {
        heard.push(text)
    }

    function middle(name) {
        var button = Find.named(pad, "button" + pad.names.indexOf(name))
        return Qt.point(button.x + button.width / 2, button.y + button.height / 2)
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

    function pressAll(names) {
        names.forEach(function(name) {
            press(1, name)
            pad.finish(1)
        })
    }

    function shownFaces() {
        var place = 0
        return pad.lines.map(function(line) {
            return line.map(function() { return Find.named(Find.named(pad, "button" + place++), "face").text }).join(" ")
        }).join("|")
    }

    function withPart(part) {
        return pad.names.filter(function(name, place) {
            return Find.named(Find.named(pad, "button" + place), part).visible
        }).join(" ")
    }

    function checkKeys() {
        Find.same(pad.fullSize > 0 && pad.fullSize <= 0.55 * height, true, "pad leaves room for the sheet")
        Find.same(pad.y + pad.height, height, "low edge of the pad")
        Find.same(pad.names.join(" "), upright.join(" "), "keys from the top left")
        pressAll(upright)
        Find.same(heardSince(), "word:SUM word:AVERAGE word:IF more 1 2 3 / ( % 4 5 6 * ) : 7 8 9 - , delete abc 0 decimal = + enter",
                  "every key in turn")
        Find.same(shownFaces(), "SUM AVERAGE IF More|1 2 3 ÷ ( %|4 5 6 × ) :|7 8 9 − , |ABC 0 . = + ", "words and signs on the keys")
        Find.same(withPart("ground"), "letters enter", "keys with a ground, as on the keyboard of the phone")
        Find.same(withPart("divider"), "2 3 / ( % 5 6 * ) : 8 9 - , decimal = +", "keys with a line at their left")
        pad.touch(1, pad.width - 2, pad.height - 1)
        pad.finish(1)
        Find.same(heardSince(), "enter", "low right corner")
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

    function checkTurned() {
        press(1, "enter")
        root.width = 960
        root.height = 540
        pad.turned = true
        pad.finish(1)
        Find.same(heardSince(), "", "key held while the phone was turned")
        Find.same(pad.names.join(" "), lying.join(" "), "keys on a turned phone")
        pressAll(lying)
        Find.same(heardSince(), "1 2 3 4 5 6 7 8 9 0 + - * / = ( ) : , % abc word:SUM word:AVERAGE word:IF more decimal delete enter",
                  "every key on a turned phone")
        Find.same(pad.fullSize < 0.4 * height, true, "a turned pad leaves most of the room to the sheet")
        Find.same([pad.x, pad.y + pad.height, pad.width].join(), [0, height, width].join(), "turned pad below the sheet")
        pad.touch(1, 1, pad.height - 1)
        pad.finish(1)
        pad.touch(1, pad.width - 1, 1)
        pad.finish(1)
        Find.same(heardSince(), "abc 0", "keys reach to the edges of the phone")
        pad.turned = false
        root.width = 540
        root.height = 960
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
            checkTurned()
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
