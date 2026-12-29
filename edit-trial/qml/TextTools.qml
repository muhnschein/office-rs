// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Column {
    id: tools

    property bool bold
    signal type()
    signal cut()
    signal copy()
    signal paste()
    signal run(string id)

    Row {
        Repeater {
            model: ["Type", "Cut", "Copy", "Paste"]

            BackgroundItem {
                width: tools.width / 4
                height: Theme.itemSizeMedium
                onClicked: [tools.type, tools.cut, tools.copy, tools.paste][index]()

                Label {
                    anchors.centerIn: parent
                    text: modelData
                }
            }
        }
    }
    Row {
        Repeater {
            model: [["B", "format.bold"], ["I", "format.italic"], ["U", "format.underline"]]

            BackgroundItem {
                width: tools.width / 3
                height: Theme.itemSizeSmall
                highlighted: down || (index === 0 && tools.bold)
                onClicked: tools.run(modelData[1])

                Label {
                    anchors.centerIn: parent
                    text: modelData[0]
                    font {
                        bold: index === 0
                        italic: index === 1
                        underline: index === 2
                    }
                }
            }
        }
    }
}
