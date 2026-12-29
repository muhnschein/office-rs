// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Column {
    id: tools

    property QtObject document
    readonly property var look: document && document.look ? document.look : ({})
    readonly property var alignments: [
        //% "Left"
        { id: "left", name: qsTrId("office-text-align-left") },
        //% "Center"
        { id: "center", name: qsTrId("office-text-align-center") },
        //% "Right"
        { id: "right", name: qsTrId("office-text-align-right") },
        //% "Justified"
        { id: "justify", name: qsTrId("office-text-align-justify") }
    ]

    signal write()

    function act(name) {
        if (name === "type")
            write()
        else if (name === "paste")
            document.paste(Clipboard.text)
        else
            Clipboard.text = document.selectedText()
        if (name === "cut")
            document.erase()
    }

    function named(names, current) {
        var all = current && names.indexOf(current) < 0 ? [current].concat(names) : names
        return all.map(function(name) { return { id: name, name: name } })
    }

    function sizes() {
        var all = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72]
        if (look.size > 0 && all.indexOf(look.size) < 0)
            all.push(look.size)
        all.sort(function(one, other) { return one - other })
        return named(all.map(String))
    }

    function fonts() {
        return named(["Arial", "Calibri", "Cambria", "Courier New", "Times New Roman"], look.font)
    }

    function choices(what) {
        switch (what) {
        case "style":
            return document.styles()
        case "size":
            return sizes()
        case "font":
            return fonts()
        default:
            return alignments
        }
    }

    function alignment() {
        var found = alignments.filter(function(one) { return one.id === look.align })
        return found.length > 0 ? found[0].name : ""
    }

    function choose(what, title, current) {
        var page = pageStack.push(Qt.resolvedUrl("ChoicePage.qml"), { title: title, choices: choices(what), current: current })
        page.chosen.connect(function(id) { document.format(what, id) })
    }

    function chooseColor() {
        var page = pageStack.push(Qt.resolvedUrl("ColorPage.qml"), { current: look.color || "" })
        page.chosen.connect(function(color) { document.format("color", color) })
    }

    Row {
        Repeater {
            model: [
                //% "Type"
                { name: "type", text: qsTrId("office-text-type") },
                //% "Cut"
                { name: "cut", text: qsTrId("office-text-cut") },
                { name: "copy", text: qsTrId("office-document-copy") },
                //% "Paste"
                { name: "paste", text: qsTrId("office-text-paste") }
            ]

            BackgroundItem {
                objectName: modelData.name
                width: tools.width / 4
                height: Theme.itemSizeSmall
                enabled: modelData.name !== "paste" || Clipboard.hasText
                onClicked: tools.act(modelData.name)

                Label {
                    anchors.centerIn: parent
                    opacity: parent.enabled ? 1 : Theme.opacityLow
                    text: modelData.text
                }
            }
        }
    }
    Row {
        Repeater {
            model: [
                //% "B"
                { name: "bold", letter: qsTrId("office-text-bold-letter") },
                //% "I"
                { name: "italic", letter: qsTrId("office-text-italic-letter") },
                //% "U"
                { name: "underline", letter: qsTrId("office-text-underline-letter") },
                //% "A"
                { name: "color", letter: qsTrId("office-text-color-letter") },
                { name: "bullets", letter: "" }
            ]

            BackgroundItem {
                id: mark

                readonly property string name: modelData.name
                readonly property bool lit: tools.look[name] === true

                objectName: name
                width: tools.width / 5
                height: Theme.itemSizeSmall
                highlighted: down || lit
                onClicked: {
                    if (name === "color")
                        tools.chooseColor()
                    else
                        tools.document.format(name, "")
                }

                Label {
                    id: letter

                    anchors.centerIn: parent
                    color: mark.highlighted ? Theme.highlightColor : Theme.primaryColor
                    font {
                        pixelSize: Theme.fontSizeLarge
                        bold: mark.name === "bold"
                        italic: mark.name === "italic"
                        underline: mark.name === "underline"
                    }
                    text: modelData.letter
                }
                Rectangle {
                    objectName: "swatch"
                    visible: mark.name === "color"
                    anchors {
                        top: letter.baseline
                        topMargin: Theme.paddingSmall / 2
                        horizontalCenter: parent.horizontalCenter
                    }
                    width: Theme.iconSizeSmall
                    height: Theme.paddingSmall
                    color: tools.look.color || Theme.primaryColor
                }
                Column {
                    visible: mark.name === "bullets"
                    anchors.centerIn: parent
                    spacing: Theme.paddingSmall

                    Repeater {
                        model: 3

                        Row {
                            spacing: Theme.paddingSmall

                            Repeater {
                                model: [1, 5]

                                Rectangle {
                                    width: modelData * Theme.paddingSmall
                                    height: Theme.paddingSmall / 2
                                    color: letter.color
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Row {
        Repeater {
            model: [
                //% "Style"
                { name: "style", label: qsTrId("office-text-style") },
                //% "Size"
                { name: "size", label: qsTrId("office-text-size") },
                //% "Font"
                { name: "font", label: qsTrId("office-text-font") },
                //% "Alignment"
                { name: "align", label: qsTrId("office-text-align") }
            ]

            BackgroundItem {
                id: choice

                readonly property string value: modelData.name === "align" ? tools.alignment() : String(tools.look[modelData.name] || "")

                objectName: modelData.name
                width: tools.width / 4
                height: Theme.itemSizeSmall
                onClicked: tools.choose(modelData.name, modelData.label, value)

                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    x: Theme.paddingMedium
                    width: parent.width - 2 * x

                    Label {
                        width: parent.width
                        font.pixelSize: Theme.fontSizeExtraSmall
                        color: Theme.secondaryColor
                        truncationMode: TruncationMode.Fade
                        text: modelData.label
                    }
                    Label {
                        width: parent.width
                        font.pixelSize: Theme.fontSizeSmall
                        color: Theme.highlightColor
                        textFormat: Text.PlainText
                        truncationMode: TruncationMode.Fade
                        text: choice.value
                    }
                }
            }
        }
    }
}
