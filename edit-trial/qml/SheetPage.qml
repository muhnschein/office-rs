// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Trial 1.0

Page {
    id: page

    property string file
    readonly property var at: paper.state.cell ? paper.state : null
    readonly property real unit: width / 400 * 1.2
    property bool editing
    property bool lettersWanted
    property string cell
    property int last: -1
    property string put
    property string result
    property bool wrong

    function toPage(y) {
        return y < paper.cut ? y : y + paper.gap
    }

    function report() {
        return [paper.state.cell, "input", paper.state.input, "shown", paper.state.shown, "editing", editing, "field", field.text, field.cursorPosition, "result", result, "wrong", wrong, "gap", Math.round(paper.cut), Math.round(paper.gap), "keyboard", field.activeFocus, "note", paper.state.note].join(" ")
    }

    function cellPoint(column, row) {
        var p = paper.mapToItem(null, (column + 0.5) * 64 * unit, toPage((row + 0.5) * 20 * unit))
        return p.x + " " + p.y
    }

    function edit() {
        cell = paper.state.cell
        field.text = paper.state.input
        field.cursorPosition = field.text.length
        last = -1
        result = paper.state.shown
        wrong = false
        editing = true
        motion.openAt((paper.state.rect.y + paper.state.rect.h) * unit)
        field.forceActiveFocus()
    }

    function done(keep) {
        Qt.inputMethod.commit()
        if (keep && field.text !== paper.state.input)
            paper.run("set", field.text)
        leave()
    }

    function leave() {
        editing = false
        lettersWanted = false
        field.focus = false
        motion.close()
    }

    function key(text) {
        Qt.inputMethod.commit()
        if (text === "enter") {
            done(true)
            return
        }
        var line = field._editor
        if (text === "delete") {
            if (line.selectionStart !== line.selectionEnd)
                line.remove(line.selectionStart, line.selectionEnd)
            else if (line.cursorPosition > 0)
                line.remove(line.cursorPosition - 1, line.cursorPosition)
            last = -1
            return
        }
        if (line.selectionStart !== line.selectionEnd)
            line.remove(line.selectionStart, line.selectionEnd)
        line.insert(line.cursorPosition, text)
        last = -1
    }

    allowedOrientations: Orientation.Portrait
    onStatusChanged: {
        if (status === PageStatus.Active && !at)
            paper.open(samples + "/" + file, 0)
    }

    PageHeader {
        id: header

        title: page.file
    }
    SilicaFlickable {
        id: flick


        anchors {
            top: header.bottom
            bottom: pad.top
        }
        width: parent.width
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: contentX <= 0 && !moving && !touch.leftwards ? Flickable.VerticalFlick : Flickable.HorizontalAndVerticalFlick
        contentWidth: paper.width
        contentHeight: paper.height + motion.reserved - paper.gap
        onMovementEnded: touch.leftwards = false
        onHeightChanged: {
            if (!page.editing)
                return
            var bottom = paper.cut + fold.fullHeight + Theme.paddingLarge
            if (bottom > contentY + height)
                contentY = bottom - height
        }

        Paper {
            id: paper

            property string wanted

            width: Math.max(page.width, (state.w || 0) * scaling)
            height: Math.max(1, (state.h || 0) * scaling) + gap
            scaling: page.unit
            seen: Qt.rect(flick.contentX, flick.contentY, flick.width, flick.height)
            onStateChanged: {
                if (state.tapped && page.editing) {
                    var p = paper.point(field.text, field.cursorPosition, page.last, state.tapped.name)
                    if (p.text) {
                        field.text = p.text
                        field.cursorPosition = p.caret
                        page.last = p.start
                    } else {
                        page.done(true)
                        paper.wanted = state.tapped.name
                        paper.touch(0, state.tapped.rect.x + 1, state.tapped.rect.y + 1)
                    }
                    return
                }
                if (state.tried && page.editing) {
                    page.wrong = !!state.tried.error
                    page.result = page.wrong ? "…" : String(state.tried.value)
                }
                if (wanted === "any" || wanted === state.cell) {
                    wanted = ""
                    page.edit()
                }
            }

            MouseArea {
                id: touch

                property real pressX
                property bool leftwards

                anchors.fill: parent
                onPressed: {
                    leftwards = false
                    pressX = mouse.x
                }
                onPositionChanged: leftwards = mouse.x < pressX
                onClicked: {
                    Qt.inputMethod.commit()
                    paper.wanted = page.editing ? "" : "any"
                    paper.touch(page.editing ? 1 : 0, mouse.x / page.unit, paper.toDocument(mouse.y) / page.unit)
                }
            }
            Rectangle {
                visible: !!page.at
                x: page.at ? page.at.rect.x * page.unit : 0
                y: page.at ? page.toPage(page.at.rect.y * page.unit) : 0
                width: page.at ? page.at.rect.w * page.unit : 0
                height: page.at ? page.at.rect.h * page.unit : 0
                color: "transparent"
                border {
                    width: Math.max(3, Theme.paddingSmall / 3)
                    color: Theme.highlightBackgroundColor
                }
            }
            Fold {
                id: fold

                x: flick.contentX
                y: paper.cut
                width: flick.width
                height: paper.gap
                visible: paper.gap > 0 || page.editing
                toolsHeight: Theme.itemSizeExtraSmall + Theme.itemSizeMedium

                Label {
                    x: Theme.horizontalPageMargin
                    height: Theme.itemSizeExtraSmall
                    verticalAlignment: Text.AlignVCenter
                    color: Theme.highlightColor
                    text: page.cell
                }
                Label {
                    anchors.right: close.left
                    height: Theme.itemSizeExtraSmall
                    verticalAlignment: Text.AlignVCenter
                    color: page.wrong ? Theme.secondaryColor : Theme.highlightColor
                    text: page.result
                }
                IconButton {
                    id: close

                    anchors.right: parent.right
                    width: Theme.itemSizeSmall
                    height: Theme.itemSizeExtraSmall
                    icon.source: "image://theme/icon-m-clear"
                    onClicked: page.leave()
                }
                TextField {
                    id: field

                    y: Theme.itemSizeExtraSmall
                    width: parent.width
                    labelVisible: false
                    focusOutBehavior: FocusBehavior.KeepFocus
                    softwareInputPanelEnabled: page.lettersWanted
                    inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                    onTextChanged: {
                        if (!page.editing)
                            return
                        if (text.charAt(0) === "=")
                            paper.run("try", text)
                        else
                            page.result = text
                    }
                    EnterKey.onClicked: page.done(true)
                }
            }
        }
        VerticalScrollDecorator {}
    }
    Motion {
        id: motion

        flick: flick
        paper: paper
        fold: fold
    }
    NumberPad {
        id: pad

        anchors.bottom: parent.bottom
        open: page.editing && !page.lettersWanted
        onKey: page.key(text)
        onLetters: {
            page.lettersWanted = true
            field.forceActiveFocus()
            Qt.inputMethod.show()
        }
    }
}
