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
    property string goal
    property bool asked
    property string askedText
    property int askedCaret
    property var held: []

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

    function padPoint(key) {
        var p = pad.pointOf(key)
        return p.x + " " + p.y
    }

    function stripPoint() {
        var p = paper.mapToItem(null, flick.contentX + 200, paper.cut + 15)
        return p.x + " " + p.y
    }

    function lowEdge() {
        return "gap ends at " + Math.round(paper.cut + paper.gap - flick.contentY) + " of " + flick.height + ", scrolled " + Math.round(flick.contentY)
    }

    function padRise() {
        return "pad " + Math.round(pad.height) + " of " + pad.fullHeight
    }

    function fill(text) {
        field.text = text
    }

    function picked() {
        return cell + " '" + field.text + "' selected '" + field._editor.selectedText + "'"
    }

    function swipedAway() {
        field._editor.focus = false
    }

    function edit() {
        catchUp()
        cell = paper.state.cell
        field.text = paper.state.input
        field.cursorPosition = field.text.length
        if (field.text.charAt(0) !== "=")
            field._editor.selectAll()
        last = -1
        result = paper.state.shown
        wrong = false
        editing = true
        motion.openAt((paper.state.rect.y + paper.state.rect.h) * unit)
        field.forceActiveFocus()
        note()
        settle.restart()
    }

    function settled() {
        if (!editing)
            return
        catchUp()
        if (field.text.charAt(0) !== "=")
            field._editor.selectAll()
        answered()
    }

    function done(then) {
        Qt.inputMethod.commit()
        goal = then
        if (field.text !== paper.state.input)
            paper.run("set", JSON.stringify({ cell: cell, input: field.text }))
        else
            move()
    }

    function move() {
        if (goal.length === 0) {
            leave()
            return
        }
        editing = false
        paper.wantedBy = paper.run("selection.set", JSON.stringify({ cell: goal }))
    }

    function word(name) {
        if (asked) {
            held.push(["word", name])
            return
        }
        key((field.text.length === 0 || field.selectedText === field.text ? "=" : "") + name + "(")
    }

    function leave() {
        asked = false
        held = []
        editing = false
        lettersWanted = false
        settle.stop()
        field.focus = false
        motion.close()
    }

    function ask() {
        Qt.inputMethod.commit()
        field._editor.deselect()
        note()
    }

    function note() {
        askedText = field.text
        askedCaret = field.cursorPosition
        asked = true
    }

    function catchUp() {
        if (!asked)
            return
        Qt.inputMethod.commit()
        var now = field.text
        var tail = askedText.length - askedCaret
        var same = 0
        while (same < askedCaret && same < now.length - tail && now.charAt(same) === askedText.charAt(same))
            same += 1
        for (var i = same; i < askedCaret; ++i)
            held.push(["key", "delete"])
        for (i = same; i < now.length - tail; ++i)
            held.push(["key", now.charAt(i)])
        field.text = askedText
        field.cursorPosition = askedCaret
    }

    function answered() {
        asked = false
        var keys = held
        held = []
        for (var i = 0; i < keys.length; ++i)
            keys[i][0] === "word" ? word(keys[i][1]) : key(keys[i][1])
    }

    function key(text) {
        if (asked) {
            held.push(["key", text])
            return
        }
        Qt.inputMethod.commit()
        if (text === "enter") {
            ask()
            done("")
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
            var top = paper.cut - page.at.rect.h * page.unit
            contentY = Math.max(0, Math.min(top, Math.max(motion.base, bottom - height)))
        }

        Paper {
            id: paper

            property double wantedBy

            width: Math.max(page.width, (state.w || 0) * scaling)
            height: Math.max(1, (state.h || 0) * scaling) + gap
            scaling: page.unit
            seen: Qt.rect(flick.contentX, flick.contentY, flick.width, flick.height)
            onStateChanged: {
                if (state.tapped && page.editing) {
                    page.catchUp()
                    var p = paper.point(field.text, field.cursorPosition, page.last, state.tapped.name)
                    if (p.text) {
                        page.asked = false
                        field.text = p.text
                        field.cursorPosition = p.caret
                        page.last = p.start
                        page.answered()
                    } else {
                        page.done(state.tapped.name)
                    }
                    return
                }
                if (state.set && page.editing) {
                    page.catchUp()
                    if (!state.set.error) {
                        page.move()
                        return
                    }
                    page.wrong = true
                    page.result = state.set.error
                    page.answered()
                    return
                }
                if (state.tried && page.editing && state.tried.input === field.text) {
                    page.wrong = !!state.tried.error
                    page.result = page.wrong ? "…" : state.tried.value
                }
                if (wantedBy > 0 && state.seq >= wantedBy) {
                    wantedBy = 0
                    page.edit()
                }
            }

            MouseArea {
                id: touch

                property real pressX
                property real pressY
                property bool leftwards

                anchors.fill: parent
                onPressed: {
                    leftwards = false
                    pressX = mouse.x
                    pressY = mouse.y
                }
                onPositionChanged: leftwards = mouse.x < pressX
                onClicked: {
                    if (Math.abs(mouse.x - pressX) > Theme.startDragDistance || Math.abs(mouse.y - pressY) > Theme.startDragDistance)
                        return
                    Qt.inputMethod.commit()
                    var seq = paper.touch(page.editing ? 1 : 0, mouse.x / page.unit, paper.toDocument(mouse.y) / page.unit)
                    if (page.editing)
                        page.ask()
                    else
                        paper.wantedBy = seq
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
                    anchors {
                        right: close.left
                        left: parent.left
                        leftMargin: 2 * Theme.itemSizeSmall
                    }
                    horizontalAlignment: Text.AlignRight
                    maximumLineCount: page.wrong ? 3 : 1
                    wrapMode: page.wrong ? Text.WordWrap : Text.NoWrap
                    elide: Text.ElideRight
                    font.pixelSize: page.wrong ? Theme.fontSizeTiny : Theme.fontSizeMedium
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
                    autoScrollEnabled: false
                    focusOutBehavior: FocusBehavior.KeepFocus
                    softwareInputPanelEnabled: page.lettersWanted
                    onActiveFocusChanged: {
                        if (!activeFocus && page.lettersWanted) {
                            page.lettersWanted = false
                            backToPad.start()
                        }
                    }
                    inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                    onTextChanged: {
                        if (!page.editing || page.asked)
                            return
                        if (text.charAt(0) === "=")
                            paper.run("try", text)
                        else {
                            page.wrong = false
                            page.result = text
                        }
                    }
                    EnterKey.onClicked: page.key("enter")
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
        room: page.height - header.height - (page.lettersWanted ? 0 : pad.fullHeight)
    }
    Timer {
        id: settle

        interval: 20
        onTriggered: page.settled()
    }
    Timer {
        id: backToPad

        interval: 1
        onTriggered: if (page.editing) field.forceActiveFocus()
    }
    NumberPad {
        id: pad

        anchors.bottom: parent.bottom
        open: page.editing && !page.lettersWanted && !Qt.inputMethod.visible && pageStack.panelSize === 0
        onKey: page.key(text)
        onWord: page.word(name)
        onLetters: {
            page.lettersWanted = true
            field.forceActiveFocus()
            Qt.inputMethod.show()
        }
    }
}
