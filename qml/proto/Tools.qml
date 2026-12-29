// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Column {
    id: tools

    height: Theme.itemSizeMedium + 2 * Theme.itemSizeSmall

    Row {
        height: Theme.itemSizeMedium

        Repeater {
            model: [
                { icon: "icon-m-clipboard", text: "Cut" },
                { icon: "icon-m-file-document-light", text: "Copy" },
                { icon: "icon-m-clipboard", text: "Paste" },
                { icon: "icon-m-search", text: "Find" }
            ]

            ToolButton {
                width: tools.width / 4
                icon: "image://theme/" + modelData.icon
                text: modelData.text
            }
        }
    }
    Row {
        height: Theme.itemSizeSmall

        Repeater {
            model: ["B", "I", "U", "Colour", "List"]

            BackgroundItem {
                width: tools.width / 5
                height: Theme.itemSizeSmall
                highlighted: down || index === 0

                Label {
                    anchors.centerIn: parent
                    text: modelData
                    font {
                        bold: index === 0
                        italic: index === 1
                        underline: index === 2
                    }
                }
            }
        }
    }
    Row {
        height: Theme.itemSizeSmall

        Repeater {
            model: [["Style", "Body text"], ["Size", "11"], ["Font", "Calibri"]]

            BackgroundItem {
                width: tools.width / 3
                height: Theme.itemSizeSmall

                Column {
                    x: Theme.paddingLarge
                    anchors.verticalCenter: parent.verticalCenter

                    Label {
                        text: modelData[0]
                        font.pixelSize: Theme.fontSizeTiny
                        color: Theme.secondaryColor
                    }
                    Label {
                        text: modelData[1]
                        font.pixelSize: Theme.fontSizeSmall
                        color: Theme.highlightColor
                    }
                }
            }
        }
    }
}
