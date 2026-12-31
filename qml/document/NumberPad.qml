// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Rectangle {
    id: pad

    property bool open
    property bool beside
    property real roomWidth
    property real roomHeight
    property string decimal: "."
    readonly property real fullSize: beside ? roomWidth / 2 : wordHeight + 4 * Theme.itemSizeSmall
    readonly property var names: [
        "letters", "SUM", "AVERAGE", "IF", "more",
        "7", "8", "9", "/", "(", "delete",
        "4", "5", "6", "*", ")", "%",
        "1", "2", "3", "-", ":", ",",
        "0", "decimal", "=", "+", "enter"
    ]
    readonly property var faces: ({
        //% "abc"
        letters: qsTrId("office-pad-letters"),
        //% "More"
        more: qsTrId("office-pad-more"),
        decimal: decimal, "/": "÷", "*": "×", "-": "−"
    })
    readonly property var pictures: ({
        "delete": "image://theme/icon-m-backspace-keypad",
        enter: "image://theme/icon-m-enter"
    })
    readonly property real wordHeight: Theme.itemSizeExtraSmall
    readonly property real keyHeight: (board.height - wordHeight) / 4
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

    function keyAt(x, y) {
        if (x < 0 || y < 0 || x >= board.width || y >= board.height)
            return -1
        if (y < wordHeight)
            return Math.floor(x / board.width * 5)
        var row = Math.floor((y - wordHeight) / keyHeight)
        return Math.min(names.length - 1, 5 + 6 * row + Math.floor(x / board.width * 6))
    }

    function send(index) {
        var name = names[index]
        if (name === "letters")
            letters()
        else if (name === "more")
            more()
        else if (index < 5)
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

    x: roomWidth - width
    y: roomHeight - height
    width: beside ? fullSize * shown : roomWidth
    height: beside ? roomHeight : fullSize * shown
    visible: shown > 0
    clip: shown < 1
    color: Qt.tint(Theme.overlayBackgroundColor, Theme.rgba(Theme.highlightBackgroundColor, 0.12))
    onOpenChanged: drop()
    onRepeatingChanged: pause = 500

    Behavior on shown { NumberAnimation { duration: 200; easing.type: Easing.InOutQuad } }

    Item {
        id: board

        width: pad.beside ? pad.fullSize : pad.width
        height: pad.beside ? pad.height : pad.fullSize

        Repeater {
            model: pad.names

            Rectangle {
                id: button

                readonly property bool isWord: index < 5
                readonly property bool isEnter: modelData === "enter"
                readonly property bool isDigit: "0123456789decimal".indexOf(modelData) >= 0
                readonly property bool isPressed: pad.pressed.indexOf(index) >= 0
                readonly property int place: index - 5
                readonly property real across: board.width / (isWord ? 5 : 6)
                readonly property real gap: Theme.paddingSmall / 3

                objectName: "button" + index
                x: across * (isWord ? index : place % 6) + gap
                y: (isWord ? 0 : pad.wordHeight + pad.keyHeight * Math.floor(place / 6)) + gap
                width: across * (isEnter ? 2 : 1) - 2 * gap
                height: (isWord ? pad.wordHeight : pad.keyHeight) - 2 * gap
                color: {
                    if (isPressed)
                        return Theme.rgba(Theme.highlightBackgroundColor, 0.8)
                    if (isWord)
                        return "transparent"
                    if (isEnter)
                        return Theme.rgba(Theme.highlightBackgroundColor, 0.5)
                    if (isDigit)
                        return Theme.rgba(Theme.lightPrimaryColor, Theme.colorScheme === Theme.LightOnDark ? 0.2 : 0.6)
                    return Theme.rgba(Theme.highlightBackgroundColor, 0.2)
                }

                Label {
                    objectName: "face"
                    width: parent.width
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                    font.pixelSize: button.isWord ? Theme.fontSizeExtraSmall : Theme.fontSizeMedium
                    color: {
                        if (modelData === "letters")
                            return Theme.secondaryColor
                        return button.isWord || button.isDigit ? Theme.primaryColor : Theme.highlightColor
                    }
                    text: modelData in pad.pictures ? "" : pad.faces[modelData] || modelData
                }
                Icon {
                    anchors.centerIn: parent
                    width: Theme.iconSizeSmallPlus
                    height: width
                    color: Theme.highlightColor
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
