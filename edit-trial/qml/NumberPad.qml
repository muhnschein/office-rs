// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Rectangle {
    id: pad

    readonly property var keys: [
        ["7", "7"], ["8", "8"], ["9", "9"], ["÷", "/"], ["(", "("], ["⌫", "delete"],
        ["4", "4"], ["5", "5"], ["6", "6"], ["×", "*"], [")", ")"], ["%", "%"],
        ["1", "1"], ["2", "2"], ["3", "3"], ["−", "-"], [":", ":"], [",", ","],
        ["0", "0"], [".", "."], ["=", "="], ["+", "+"], ["✓", "enter"]
    ]
    property bool open
    readonly property real fullHeight: 5 * step + Theme.paddingSmall
    readonly property real step: Theme.itemSizeSmall
    signal key(string text)
    signal word(string name)
    signal letters()

    function pointOf(key) {
        var word = ["abc", "SUM", "AVERAGE", "IF"].indexOf(key)
        return word >= 0 ? mapToItem(null, (word + 0.5) * width / 4, step / 2)
                         : mapToItem(null, (key % 6 + 0.5) * width / 6, step * (Math.floor(key / 6) + 1.5))
    }

    width: parent.width
    height: open ? fullHeight : 0
    clip: true
    color: Theme.overlayBackgroundColor

    Behavior on height { NumberAnimation { duration: 200; easing.type: Easing.InOutQuad } }

    MouseArea { anchors.fill: parent }
    Row {
        id: words

        Repeater {
            model: ["abc", "SUM", "AVERAGE", "IF"]

            BackgroundItem {
                width: pad.width / 4
                height: pad.step
                onClicked: index === 0 ? pad.letters() : pad.word(modelData)

                Label {
                    anchors.centerIn: parent
                    font.pixelSize: Theme.fontSizeSmall
                    color: index === 0 ? Theme.secondaryColor : Theme.primaryColor
                    text: modelData
                }
            }
        }
    }
    Repeater {
        model: pad.keys

        BackgroundItem {
            id: button

            x: index % 6 * pad.width / 6
            y: pad.step * (1 + Math.floor(index / 6))
            width: pad.width / 6 * (index === pad.keys.length - 1 ? 2 : 1)
            height: pad.step
            onClicked: if (modelData[1] !== "delete") pad.key(modelData[1])
            onPressed: if (modelData[1] === "delete") pad.key("delete")

            Timer {
                interval: again ? 80 : 500
                property bool again
                running: button.down && modelData[1] === "delete"
                repeat: true
                onRunningChanged: again = false
                onTriggered: {
                    again = true
                    pad.key("delete")
                }
            }
            Label {
                anchors.centerIn: parent
                color: index % 6 > 2 || index > 19 ? Theme.highlightColor : Theme.primaryColor
                font.pixelSize: Theme.fontSizeLarge
                text: modelData[0]
            }
        }
    }
}
