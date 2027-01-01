// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: tools

    property QtObject document
    property bool editing
    property alias sharing: textActions.sharing
    property bool wide

    signal write()
    signal search(string words)

    function chooseMore(home) {
        var page = pageStack.push(Qt.resolvedUrl("MorePage.qml"), { document: document, alignments: textActions.alignments })
        page.asked.connect(function(what) { textActions.choose(what, home) })
        page.shared.connect(function() {
            pageStack.pop(home)
            textActions.share()
        })
        page.searched.connect(function() {
            pageStack.pop(home)
            tools.search(tools.document.selectedText())
        })
        page.chosen.connect(function(name, value) { textActions.apply(name, value, home) })
    }

    implicitHeight: (editing && !wide ? 3 : 1) * Theme.itemSizeSmall

    TextActions {
        id: textActions

        document: tools.document
        onWrite: tools.write()
    }
    Row {
        objectName: "readingTools"
        visible: !tools.editing

        SignButton {
            objectName: "copyOnly"
            width: tools.width / 3
            sign: "../icons/copy.svg"
            name: qsTrId("office-document-copy")
            onClicked: textActions.copy()
        }
        SignButton {
            objectName: "searchWords"
            width: tools.width / 3
            sign: "image://theme/icon-m-search"
            name: qsTrId("office-document-search")
            onClicked: tools.search(tools.document.selectedText())
        }
        SignButton {
            objectName: "share"
            width: tools.width / 3
            sign: "image://theme/icon-m-share"
            //% "Share"
            name: qsTrId("office-text-share")
            onClicked: textActions.share()
        }
    }
    Grid {
        id: writingTools

        readonly property real part: tools.width / 13.5

        objectName: "writingTools"
        columns: tools.wide ? 3 : 1
        visible: tools.editing

        Row {
            SignButton {
                objectName: "cut"
                width: tools.wide ? writingTools.part : tools.width / 3
                sign: "../icons/cut.svg"
                //% "Cut"
                name: qsTrId("office-text-cut")
                enabled: !!tools.document && tools.document.selecting
                onClicked: textActions.cut()
            }
            SignButton {
                objectName: "copy"
                width: tools.wide ? writingTools.part : tools.width / 3
                sign: "../icons/copy.svg"
                name: qsTrId("office-document-copy")
                enabled: !!tools.document && tools.document.selecting
                onClicked: textActions.copy()
            }
            SignButton {
                objectName: "paste"
                width: tools.wide ? writingTools.part : tools.width / 3
                sign: "../icons/paste.svg"
                //% "Paste"
                name: qsTrId("office-text-paste")
                enabled: Clipboard.hasText || textActions.copied
                onClicked: textActions.paste()
            }
        }
        Row {
            FormatButton {
                width: tools.wide ? writingTools.part : tools.width / 5
                actions: textActions
                format: "bold"
                //% "Bold"
                name: qsTrId("office-text-bold")
            }
            FormatButton {
                width: tools.wide ? writingTools.part : tools.width / 5
                actions: textActions
                format: "italic"
                //% "Italic"
                name: qsTrId("office-text-italic")
            }
            FormatButton {
                width: tools.wide ? writingTools.part : tools.width / 5
                actions: textActions
                format: "underline"
                //% "Underline"
                name: qsTrId("office-text-underline")
            }
            SignButton {
                objectName: "color"
                width: tools.wide ? writingTools.part : tools.width / 5
                sign: "../icons/color.svg"
                //% "Text color"
                name: qsTrId("office-text-color")
                onClicked: textActions.choose("color", pageStack.currentPage)
            }
            FormatButton {
                width: tools.wide ? writingTools.part : tools.width / 5
                actions: textActions
                format: "bullets"
                //% "Bullets"
                name: qsTrId("office-text-bullets")
            }
        }
        Row {
            Repeater {
                model: [
                    //% "Style"
                    { name: "style", parts: 1.7, label: qsTrId("office-text-style") },
                    //% "Size"
                    { name: "size", parts: 1, label: qsTrId("office-text-size") },
                    //% "Font"
                    { name: "font", parts: 1.8, label: qsTrId("office-text-font") }
                ]

                ToolChoice {
                    objectName: modelData.name
                    width: tools.wide ? writingTools.part * modelData.parts : tools.width / 4
                    inset: tools.wide ? Theme.paddingMedium : Theme.horizontalPageMargin
                    label: modelData.label
                    value: String(textActions.look[modelData.name] || "")
                    onClicked: textActions.choose(modelData.name, pageStack.currentPage)
                }
            }
            MoreButton {
                width: tools.wide ? writingTools.part : tools.width / 4
                onClicked: tools.chooseMore(pageStack.currentPage)
            }
        }
    }
}
