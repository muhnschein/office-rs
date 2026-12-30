// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Share 1.0

QtObject {
    id: actions

    property QtObject document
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
        choices(what).chosen.connect(function(value) { actions.apply(what, value, home) })
    }
}
