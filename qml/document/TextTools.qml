// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Share 1.0

Item {
    id: tools

    property QtObject document
    property bool editing
    property QtObject sharing: ShareAction { mimeType: "text/plain" }
    readonly property var look: document && document.look ? document.look : ({})
    readonly property var highlights: ["#ffff00", "#00ff00", "#00ffff", "#ff00ff", "#0000ff", "#ff0000", "#000080", "#008080",
        "#008000", "#800080", "#800000", "#808000", "#808080", "#c0c0c0", "#000000"]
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

    property bool copied
    property string ownText
    property string textOnClipboard

    signal write()

    function copy() {
        if (document.selecting)
            keep(document.copy())
    }

    function cut() {
        if (!document.selecting)
            return
        keep(document.cut())
        write()
    }

    function keep(text) {
        ownText = text
        Clipboard.text = text
        textOnClipboard = Clipboard.text
        copied = true
    }

    function paste() {
        document.paste(copied && Clipboard.text === textOnClipboard ? ownText : Clipboard.text)
        write()
    }

    function share() {
        sharing.resources = [{ type: sharing.mimeType, name: "text.txt", data: document.selectedText() }]
        sharing.trigger()
    }

    function alignment() {
        var found = alignments.filter(function(one) { return one.id === look.align })
        return found.length > 0 ? found[0].name : ""
    }

    function choices(what) {
        switch (what) {
        case "style":
            return pageStack.push(Qt.resolvedUrl("ChoicePage.qml"), {
                title: qsTrId("office-text-style"), choices: document.styles(), current: look.style || ""
            })
        case "align":
            return pageStack.push(Qt.resolvedUrl("ChoicePage.qml"), {
                title: qsTrId("office-text-align"), choices: alignments, current: alignment()
            })
        case "size":
            return pageStack.push(Qt.resolvedUrl("SizePage.qml"), { current: String(look.size || "") })
        case "font":
            return pageStack.push(Qt.resolvedUrl("FontPage.qml"), { current: look.font || "" })
        case "highlight":
            return pageStack.push(Qt.resolvedUrl("ColorPage.qml"), {
                title: qsTrId("office-text-highlight"),
                //% "None"
                none: qsTrId("office-text-highlight-none"),
                current: look.highlight || "", colors: highlights
            })
        default:
            return pageStack.push(Qt.resolvedUrl("ColorPage.qml"), {
                title: qsTrId("office-text-color"),
                //% "Automatic"
                none: qsTrId("office-text-color-automatic"),
                current: look.color || ""
            })
        }
    }

    function apply(name, value, home) {
        document.format(name, value)
        pageStack.pop(home)
    }

    function choose(what, home) {
        choices(what).chosen.connect(function(value) { tools.apply(what, value, home) })
    }

    function chooseMore(home) {
        var page = pageStack.push(Qt.resolvedUrl("MorePage.qml"), { document: document, alignment: alignment() })
        page.asked.connect(function(what) { tools.choose(what, home) })
        page.chosen.connect(function(name, value) { tools.apply(name, value, home) })
    }

    implicitHeight: (editing ? 3 : 1) * Theme.itemSizeSmall

    Row {
        objectName: "readingTools"
        visible: !tools.editing

        SignButton {
            objectName: "copyOnly"
            width: tools.width / 2
            sign: "../icons/copy.svg"
            name: qsTrId("office-document-copy")
            onClicked: tools.copy()
        }
        SignButton {
            objectName: "share"
            width: tools.width / 2
            sign: "image://theme/icon-m-share"
            //% "Share"
            name: qsTrId("office-text-share")
            onClicked: tools.share()
        }
    }
    Column {
        objectName: "writingTools"
        visible: tools.editing

        Row {
            SignButton {
                objectName: "cut"
                width: tools.width / 3
                sign: "../icons/cut.svg"
                //% "Cut"
                name: qsTrId("office-text-cut")
                enabled: !!tools.document && tools.document.selecting
                onClicked: tools.cut()
            }
            SignButton {
                objectName: "copy"
                width: tools.width / 3
                sign: "../icons/copy.svg"
                name: qsTrId("office-document-copy")
                enabled: !!tools.document && tools.document.selecting
                onClicked: tools.copy()
            }
            SignButton {
                objectName: "paste"
                width: tools.width / 3
                sign: "../icons/paste.svg"
                //% "Paste"
                name: qsTrId("office-text-paste")
                enabled: Clipboard.hasText || tools.copied
                onClicked: tools.paste()
            }
        }
        Row {
            Repeater {
                model: [
                    //% "Bold"
                    { name: "bold", words: qsTrId("office-text-bold") },
                    //% "Italic"
                    { name: "italic", words: qsTrId("office-text-italic") },
                    //% "Underline"
                    { name: "underline", words: qsTrId("office-text-underline") }
                ]

                SignButton {
                    readonly property bool lit: tools.look[modelData.name] === true

                    objectName: modelData.name
                    width: tools.width / 5
                    sign: "../icons/" + modelData.name + ".svg"
                    name: modelData.words
                    highlighted: down || lit
                    onClicked: tools.document.format(modelData.name, "")
                }
            }
            SignButton {
                objectName: "color"
                width: tools.width / 5
                sign: "../icons/color.svg"
                //% "Text color"
                name: qsTrId("office-text-color")
                onClicked: tools.choose("color", pageStack.currentPage)
            }
            SignButton {
                readonly property bool lit: tools.look.bullets === true

                objectName: "bullets"
                width: tools.width / 5
                sign: "../icons/bullets.svg"
                //% "Bullets"
                name: qsTrId("office-text-bullets")
                highlighted: down || lit
                onClicked: tools.document.format("bullets", "")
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
                    { name: "font", label: qsTrId("office-text-font") }
                ]

                BackgroundItem {
                    id: choice

                    readonly property string value: String(tools.look[modelData.name] || "")

                    objectName: modelData.name
                    width: tools.width / 4
                    height: Theme.itemSizeSmall
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.label + ", " + value
                    onClicked: tools.choose(modelData.name, pageStack.currentPage)

                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        x: Theme.horizontalPageMargin
                        width: parent.width - x

                        Label {
                            width: parent.width
                            font.pixelSize: Theme.fontSizeExtraSmall
                            color: choice.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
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
            BackgroundItem {
                id: more

                objectName: "more"
                width: tools.width / 4
                height: Theme.itemSizeSmall
                Accessible.role: Accessible.Button
                Accessible.name: moreLabel.text
                onClicked: tools.chooseMore(pageStack.currentPage)

                Label {
                    id: moreLabel

                    anchors.centerIn: parent
                    color: more.highlighted ? Theme.highlightColor : Theme.primaryColor
                    //% "More"
                    text: qsTrId("office-text-more")
                }
            }
        }
    }
}
