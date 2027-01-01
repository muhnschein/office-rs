// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Rectangle {
    id: pad

    property bool open
    property bool turned
    property real roomWidth
    property real roomHeight
    property string decimal: "."
    readonly property color ground: Qt.tint(Theme.highlightDimmerColor, Theme.rgba(Theme.highlightBackgroundColor, 0.15))
    readonly property var lines: turned ? [
        ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
        ["+", "-", "*", "/", "=", "(", ")", ":", ",", "%"],
        ["letters", "SUM", "AVERAGE", "IF", "more", "decimal", "delete", "enter"]
    ] : [
        ["SUM", "AVERAGE", "IF", "more"],
        ["1", "2", "3", "/", "(", "%"],
        ["4", "5", "6", "*", ")", ":"],
        ["7", "8", "9", "-", ",", "delete"],
        ["letters", "0", "decimal", "=", "+", "enter"]
    ]
    readonly property var parts: turned ? ({ letters: 1.45, SUM: 1.3, AVERAGE: 1.6, more: 1.3, decimal: 0.9, enter: 1.45 }) : ({})
    readonly property var names: [].concat.apply([], lines)
    readonly property var words: ["SUM", "AVERAGE", "IF", "more"]
    readonly property var solid: ["letters", "enter"]
    readonly property var faces: ({
        //% "ABC"
        letters: qsTrId("office-pad-letters"),
        //% "More"
        more: qsTrId("office-pad-more"),
        decimal: decimal, "/": "÷", "*": "×", "-": "−"
    })
    readonly property var pictures: ({
        "delete": "image://theme/icon-m-backspace",
        enter: "image://theme/icon-m-enter-next"
    })
    readonly property real side: turned ? roomWidth * 0.03 : 0
    readonly property real lineHeight: turned ? roomWidth * 0.055 : roomWidth / 6
    readonly property real wordHeight: turned ? lineHeight : roomWidth * 0.116
    readonly property real margin: lineHeight * (turned ? 0.08 : 0.12)
    readonly property real fullSize: wordHeight + (lines.length - 1) * lineHeight + margin
    readonly property var keys: laidOut()
    property real shown: open ? 1 : 0
    property var fingers: ({})
    property var pressed: []
    property bool touched
    readonly property bool repeating: pressed.length === 1 && names[pressed[0]] === "delete"
    property int pause: 500

    signal key(string text)
    signal word(string name)
    signal letters()
    signal more()

    function laidOut() {
        var keys = [], y = 0
        lines.forEach(function(line, row) {
            var height = row === 0 ? wordHeight : lineHeight
            var part = function(name) { return parts[name] || 1 }
            var unit = (roomWidth - 2 * side) / line.reduce(function(sum, name) { return sum + part(name) }, 0)
            var x = side
            line.forEach(function(name, place) {
                keys.push({ x: x, y: y, width: unit * part(name), height: height,
                            divided: place > 0 && isPlain(name) && isPlain(line[place - 1]) })
                x += unit * part(name)
            })
            y += height
        })
        return keys
    }

    function isPlain(name) {
        return !(name in pictures) && words.indexOf(name) < 0 && solid.indexOf(name) < 0
    }

    function keyAt(x, y) {
        if (x < 0 || y < 0 || x >= roomWidth || y >= fullSize)
            return -1
        var place = Math.max(side, Math.min(roomWidth - side - 1, x))
        for (var i = names.length - 1; i > 0; --i) {
            if (y >= keys[i].y && place >= keys[i].x)
                return i
        }
        return 0
    }

    function send(index) {
        var name = names[index]
        if (name === "letters")
            letters()
        else if (name === "more")
            more()
        else if (words.indexOf(name) >= 0)
            word(name)
        else
            key(name)
    }

    function show() {
        touched = Object.keys(fingers).length > 0
        var keys = []
        for (var id in fingers) {
            if (fingers[id].inside)
                keys.push(fingers[id].key)
        }
        pressed = keys
    }

    function finish(id) {
        var finger = fingers[id]
        delete fingers[id]
        show()
        if (finger && finger.inside && !finger.repeated)
            send(finger.key)
    }

    function touch(id, x, y) {
        for (var other in fingers)
            finish(other)
        if (!open)
            return
        fingers[id] = { key: keyAt(x, y), inside: true, repeated: false }
        show()
    }

    function drag(id, x, y) {
        var finger = fingers[id]
        if (!finger)
            return
        var inside = keyAt(x, y) === finger.key
        if (inside !== finger.inside) {
            finger.inside = inside
            show()
        }
    }

    function drop() {
        fingers = {}
        show()
    }

    function repeat() {
        for (var id in fingers)
            fingers[id].repeated = true
        key("delete")
    }

    y: roomHeight - height
    width: roomWidth
    height: fullSize * shown
    visible: shown > 0
    clip: shown < 1
    gradient: Gradient {
        GradientStop { position: 0; color: pad.ground }
        GradientStop { position: 1; color: Qt.tint(Theme.highlightDimmerColor, Theme.rgba(Theme.highlightBackgroundColor, 0.25)) }
    }
    onOpenChanged: drop()
    onTurnedChanged: drop()
    onRepeatingChanged: pause = 500

    Behavior on shown { NumberAnimation { duration: 200; easing.type: Easing.InOutQuad } }

    Item {
        id: board

        width: pad.width
        height: pad.fullSize

        Repeater {
            model: pad.names

            Item {
                id: button

                readonly property var place: pad.keys[index]
                readonly property bool isSolid: pad.solid.indexOf(modelData) >= 0
                readonly property bool isWord: isSolid || pad.words.indexOf(modelData) >= 0
                readonly property bool isPressed: pad.pressed.indexOf(index) >= 0

                objectName: "button" + index
                x: place.x
                y: place.y
                width: place.width
                height: place.height

                Rectangle {
                    objectName: "ground"
                    anchors { fill: parent; margins: pad.margin }
                    radius: Theme.paddingSmall
                    visible: button.isSolid || button.isPressed
                    color: button.isPressed ? Theme.rgba(Theme.highlightBackgroundColor, Theme.highlightBackgroundOpacity)
                                            : Theme.rgba(Theme.primaryColor, 0.17)
                }
                Rectangle {
                    objectName: "divider"
                    visible: button.place.divided
                    width: Math.max(1, Math.round(Theme.pixelRatio))
                    height: parent.height / 2
                    gradient: Gradient {
                        GradientStop { position: 0; color: Theme.rgba(Theme.primaryColor, 0.33) }
                        GradientStop { position: 0.1; color: Theme.rgba(Theme.primaryColor, 0.06) }
                        GradientStop { position: 1; color: Theme.rgba(Theme.primaryColor, 0) }
                    }
                }
                Label {
                    objectName: "face"
                    width: parent.width
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignHCenter
                    truncationMode: TruncationMode.Fade
                    font.pixelSize: button.isWord ? Theme.fontSizeSmall : Theme.fontSizeLarge
                    color: button.isPressed ? Theme.highlightColor : Theme.primaryColor
                    text: modelData in pad.pictures ? "" : pad.faces[modelData] || modelData
                }
                Icon {
                    anchors.centerIn: parent
                    highlighted: button.isPressed
                    source: pad.pictures[modelData] || ""
                }
            }
        }
    }
    MultiPointTouchArea {
        function each(points, act) {
            for (var i = 0; i < points.length; ++i)
                act(points[i].pointId, points[i].x, points[i].y)
        }

        anchors.fill: board
        enabled: pad.open
        onPressed: each(touchPoints, pad.touch)
        onUpdated: each(touchPoints, pad.drag)
        onReleased: each(touchPoints, pad.finish)
        onCanceled: pad.drop()
    }
    Timer {
        interval: pad.pause
        repeat: true
        running: pad.repeating
        onTriggered: {
            pad.pause = 80
            pad.repeat()
        }
    }
}
