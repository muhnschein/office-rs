// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: tools

    property QtObject document
    readonly property var slide: document && document.slide ? document.slide : ({})
    readonly property bool inText: !!slide.frame
    property bool wide

    signal pencil()
    signal write()
    signal changed(string name)

    function change(name, value, home) {
        changed(name)
        document.changeSlide(name, value)
        pageStack.pop(home)
    }

    function backgroundName(kind) {
        switch (kind) {
        case "picture":
            //% "Picture"
            return qsTrId("office-slide-background-picture")
        case "gradient":
            //% "Gradient"
            return qsTrId("office-slide-background-gradient")
        case "pattern":
            //% "Pattern"
            return qsTrId("office-slide-background-pattern")
        default:
            //% "None"
            return qsTrId("office-slide-background-none")
        }
    }

    function chooseBackground(home) {
        var page = pageStack.push(Qt.resolvedUrl("ColorPage.qml"), {
            title: qsTrId("office-slide-background"), none: qsTrId("office-slide-background-none"),
            current: slide.background || slide.backgroundKind
        })
        page.chosen.connect(function(color) { tools.change("background", color, home) })
    }

    function choosePlace(home) {
        var places = []
        for (var i = 0; i < document.pageCount; ++i)
            places.push({ id: String(i), number: String(i + 1), name: document.pageName(i) })
        var page = pageStack.push(Qt.resolvedUrl("ChoicePage.qml"), {
            title: qsTrId("office-slide-move"), choices: places, current: places[slide.page].id
        })
        page.chosen.connect(function(place) { tools.change("move", place, home) })
    }

    function chooseMore(home) {
        var page = pageStack.push(Qt.resolvedUrl("SlideMorePage.qml"), { document: document })
        page.asked.connect(function(what) {
            if (what === "move")
                tools.choosePlace(home)
            else
                textActions.choose(what, home)
        })
        page.formatted.connect(function(name) { textActions.apply(name, "", home) })
        page.changed.connect(function(name) { tools.change(name, "", home) })
    }

    height: (wide ? 1 : 3) * Theme.itemSizeSmall

    TextActions {
        id: textActions

        document: tools.document
        onWrite: tools.write()
    }
    Grid {
        id: buttons

        readonly property real part: tools.width / 15

        columns: tools.wide ? 3 : 1

        Row {
            SignButton {
                objectName: "type"
                width: tools.wide ? buttons.part : tools.width / 4
                sign: "../icons/type.svg"
                //% "Type"
                name: qsTrId("office-slide-type")
                enabled: tools.inText
                onClicked: tools.pencil()
            }
            SignButton {
                objectName: "cut"
                width: tools.wide ? buttons.part : tools.width / 4
                sign: "../icons/cut.svg"
                name: qsTrId("office-text-cut")
                enabled: tools.inText && tools.document.selecting
                onClicked: textActions.cut()
            }
            SignButton {
                objectName: "copy"
                width: tools.wide ? buttons.part : tools.width / 4
                sign: "../icons/copy.svg"
                name: qsTrId("office-document-copy")
                enabled: tools.inText && tools.document.selecting
                onClicked: textActions.copy()
            }
            SignButton {
                objectName: "paste"
                width: tools.wide ? buttons.part : tools.width / 4
                sign: "../icons/paste.svg"
                name: qsTrId("office-text-paste")
                enabled: tools.inText && (Clipboard.hasText || textActions.copied)
                onClicked: textActions.paste()
            }
        }
        Row {
            FormatButton {
                width: tools.wide ? buttons.part : tools.width / 5
                enabled: tools.inText
                actions: textActions
                format: "bold"
                name: qsTrId("office-text-bold")
            }
            FormatButton {
                width: tools.wide ? buttons.part : tools.width / 5
                enabled: tools.inText
                actions: textActions
                format: "italic"
                name: qsTrId("office-text-italic")
            }
            SignButton {
                objectName: "color"
                width: tools.wide ? buttons.part : tools.width / 5
                enabled: tools.inText
                sign: "../icons/color.svg"
                name: qsTrId("office-text-color")
                onClicked: textActions.choose("color", pageStack.currentPage)
            }
            FormatButton {
                width: tools.wide ? buttons.part : tools.width / 5
                enabled: tools.inText
                actions: textActions
                format: "bullets"
                name: qsTrId("office-text-bullets")
            }
            SignButton {
                objectName: "align"
                width: tools.wide ? buttons.part : tools.width / 5
                enabled: tools.inText
                sign: "../icons/align.svg"
                name: qsTrId("office-text-align")
                onClicked: textActions.choose("align", pageStack.currentPage)
            }
        }
        Row {
            ToolChoice {
                objectName: "size"
                width: tools.wide ? buttons.part * 1.1 : tools.width / 5
                inset: tools.wide ? Theme.paddingMedium : Theme.horizontalPageMargin
                enabled: tools.inText
                label: qsTrId("office-text-size")
                value: tools.inText ? String(textActions.look.size || "") : ""
                onClicked: textActions.choose("size", pageStack.currentPage)
            }
            ToolChoice {
                objectName: "font"
                width: tools.wide ? buttons.part * 1.6 : tools.width * 0.3
                inset: tools.wide ? Theme.paddingMedium : Theme.horizontalPageMargin
                enabled: tools.inText
                label: qsTrId("office-text-font")
                value: tools.inText ? textActions.look.font || "" : ""
                onClicked: textActions.choose("font", pageStack.currentPage)
            }
            ToolChoice {
                objectName: "background"
                width: tools.wide ? buttons.part * 2.3 : tools.width * 0.3
                inset: tools.wide ? Theme.paddingMedium : Theme.horizontalPageMargin
                //% "Background"
                label: qsTrId("office-slide-background")
                value: swatch.length > 0 ? "" : tools.backgroundName(tools.slide.backgroundKind)
                swatch: tools.slide.background || ""
                onClicked: tools.chooseBackground(pageStack.currentPage)
            }
            MoreButton {
                width: tools.wide ? buttons.part : tools.width / 5
                onClicked: tools.chooseMore(pageStack.currentPage)
            }
        }
    }
}
