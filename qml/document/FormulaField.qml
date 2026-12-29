// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

FocusScope {
    id: formula

    property string place
    property string result
    property string problem
    property string decimal: "."
    property var references: []
    property bool letters
    readonly property var hues: Theme.colorScheme === Theme.LightOnDark
                                ? ["#ffb27a", "#cdb8ff", "#a5e08c", "#ffa8cb"]
                                : ["#8f3f00", "#5a35b0", "#24601a", "#a01558"]
    readonly property var paperHues: ["#d9680f", "#7a52e0", "#3c8f2c", "#d0357f"]
    readonly property string text: line.text
    readonly property int caret: line.cursorPosition
    readonly property bool hasKeyboard: letters && line.activeFocus
    property bool editing
    property bool quiet
    property var kept

    signal edited()
    signal accepted()
    signal cancelled()
    signal keyboardGone()

    function begin(text, replace) {
        quiet = true
        kept = undefined
        Qt.inputMethod.commit()
        line.text = text
        line.forceActiveFocus()
        line.cursorPosition = text.length
        if (replace)
            line.selectAll()
        quiet = false
        editing = true
        if (replace && letters)
            reselect.restart()
    }

    function put(text, caret) {
        quiet = true
        Qt.inputMethod.commit()
        var before = line.text
        line.text = text
        line.cursorPosition = caret
        quiet = false
        if (text !== before)
            edited()
    }

    function replace(from, to, added) {
        if (from === to && added.length === 0)
            return
        quiet = true
        line._editor.remove(from, to)
        line._editor.insert(from, added)
        line.cursorPosition = from + added.length
        quiet = false
        edited()
    }

    function insert(added) {
        replace(line.selectionStart, line.selectionEnd, added)
    }

    function erase() {
        var from = line.selectionStart
        var to = line.selectionEnd
        if (from === to && from > 0)
            from -= /[\ud800-\udbff][\udc00-\udfff]$/.test(text.slice(0, from)) ? 2 : 1
        replace(from, to, "")
    }

    function press(key) {
        Qt.inputMethod.commit()
        if (key === "enter")
            accepted()
        else if (key === "delete")
            erase()
        else if (key === "decimal")
            insert(line.selectionStart > 0 && text.charAt(0) === "=" ? "." : decimal)
        else
            insert(key)
    }

    function keep() {
        kept = { from: line.selectionStart, to: line.selectionEnd }
    }

    function restore() {
        if (kept)
            line.select(kept.from, kept.to)
        kept = undefined
    }

    function resume() {
        line.forceActiveFocus()
        restore()
    }

    function word(name) {
        Qt.inputMethod.commit()
        restore()
        var everything = line.selectionStart === 0 && line.selectionEnd === text.length
        insert((everything ? "=" : "") + name + "(")
    }

    function finish() {
        editing = false
        Qt.inputMethod.commit()
        focus = false
    }

    function parts() {
        var all = []
        var at = 0
        function add(end, color) {
            if (end > at)
                all.push({ text: text.slice(at, end).replace(/[\x00-\x1f]/g, " "), x: line._editor.positionToRectangle(at).x, color: color })
            at = end
        }
        references.slice().sort(function(a, b) { return a.start - b.start }).forEach(function(part) {
            if (part.start < at || part.end > text.length)
                return
            add(part.start, Theme.primaryColor)
            add(part.end, hues[part.number % 4])
        })
        add(text.length, Theme.primaryColor)
        return all
    }

    implicitHeight: Theme.itemSizeMedium + (problem.length > 0 ? trouble.height + Theme.paddingMedium : 0)

    Item {
        id: row

        width: parent.width
        height: Theme.itemSizeMedium

        Label {
            id: name

            x: Theme.paddingLarge
            anchors.verticalCenter: parent.verticalCenter
            font.pixelSize: Theme.fontSizeExtraSmall
            color: Theme.secondaryColor
            text: formula.place
        }
        TextField {
            id: line

            readonly property bool coloured: formula.references.length > 0 && !inputMethodComposing
                                             && !/[\t\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufefc]/.test(text)
            readonly property var parts: coloured ? formula.parts() : []
            property int most

            objectName: "line"
            anchors {
                left: name.right
                leftMargin: Theme.paddingMedium
                right: outcome.left
                rightMargin: Theme.paddingMedium
            }
            height: parent.height
            textMargin: 0
            textTopMargin: (height - _editor.implicitHeight) / 2
            labelVisible: false
            background: null
            horizontalAlignment: Text.AlignLeft
            color: coloured ? "transparent" : Theme.primaryColor
            focusOutBehavior: FocusBehavior.KeepFocus
            softwareInputPanelEnabled: formula.letters
            inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
            EnterKey.iconSource: "image://theme/icon-m-enter-accept"
            EnterKey.onClicked: formula.press("enter")
            onPartsChanged: most = Math.max(most, parts.length)
            onTextChanged: {
                reselect.stop()
                if (!formula.quiet)
                    formula.edited()
            }
            onSoftwareInputPanelEnabledChanged: {
                if (!softwareInputPanelEnabled) {
                    Qt.inputMethod.hide()
                } else if (formula.editing) {
                    forceActiveFocus()
                    Qt.inputMethod.show()
                }
            }
            onActiveFocusChanged: {
                if (activeFocus || _editor.focus || !formula.editing || !formula.letters)
                    return
                formula.keyboardGone()
                refocus.start()
            }

            Item {
                objectName: "colours"
                x: line._editor.x
                y: line._editor.y

                Repeater {
                    model: line.most

                    Text {
                        readonly property var part: line.parts[index]

                        x: part ? part.x : 0
                        font: line.font
                        color: part ? part.color : "transparent"
                        textFormat: Text.PlainText
                        text: part ? part.text : ""
                    }
                }
            }
        }
        Rectangle {
            anchors {
                left: line.left
                right: line.right
                bottom: parent.bottom
                bottomMargin: Theme.paddingMedium
            }
            height: Math.max(1, Math.round(Theme.pixelRatio))
            color: Theme.primaryColor
        }
        Label {
            id: outcome

            objectName: "outcome"
            anchors {
                right: close.left
                verticalCenter: parent.verticalCenter
            }
            width: Math.min(implicitWidth, row.width / 3)
            elide: Text.ElideRight
            textFormat: Text.PlainText
            color: Theme.highlightColor
            text: formula.result
        }
        IconButton {
            id: close

            objectName: "close"
            anchors.right: parent.right
            width: Theme.itemSizeSmall
            height: parent.height
            icon.source: "image://theme/icon-m-input-remove"
            onClicked: formula.cancelled()
        }
    }
    Label {
        id: trouble

        objectName: "trouble"
        anchors.top: row.bottom
        x: Theme.paddingLarge
        width: parent.width - 2 * x
        visible: text.length > 0
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        font.pixelSize: Theme.fontSizeExtraSmall
        color: Theme.primaryColor
        text: formula.problem
    }
    Timer {
        id: reselect

        interval: 10
        onTriggered: line.selectAll()
    }
    Timer {
        id: refocus

        interval: 1
        onTriggered: {
            if (formula.editing && !formula.letters)
                line.forceActiveFocus()
        }
    }
}
