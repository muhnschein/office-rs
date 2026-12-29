// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Trial 1.0

Page {
    id: page

    property string file
    readonly property var at: paper.state.caret ? paper.state : null
    readonly property real unit: paper.scaling
    readonly property bool selecting: !!at && at.selecting
    readonly property bool dragging: startHandle.held || endHandle.held || caretHandle.held
    readonly property bool writing: paper.typing && paper.activeFocus
    readonly property string gapNow: Math.round(paper.cut) + "+" + Math.round(paper.gap) + " view " + Math.round(flick.contentY)
    property bool wantFold
    property bool placing
    property double awaited

    function toPage(y) {
        return y < paper.cut ? y : y + paper.gap
    }

    function lowest(marks) {
        var bottom = 0
        for (var i = 0; i < marks.length; ++i)
            bottom = Math.max(bottom, marks[i].y + marks[i].h)
        return bottom
    }

    function handleAt() {
        var p = endHandle.mapToItem(null, endHandle.width / 2, endHandle.height / 2)
        return Math.round(p.x) + " " + Math.round(p.y)
    }

    function type() {
        wantFold = false
        motion.close()
        paper.typing = true
        paper.forceActiveFocus()
        Qt.inputMethod.show()
    }

    function rest() {
        Qt.inputMethod.commit()
        paper.typing = false
        paper.focus = false
        Qt.inputMethod.hide()
    }

    function reveal() {
        var now = paper.state
        if (!now.caret || dragging || !writing || now.seq < awaited)
            return
        var box = now.selecting ? now.end : now.caret
        var top = header.height + page.toPage(box.y * unit) - Theme.paddingMedium
        var bottom = header.height + page.toPage((box.y + box.h) * unit) + Theme.itemSizeSmall
        if (bottom > flick.contentY + flick.height)
            flick.contentY = bottom - flick.height
        else if (top < flick.contentY)
            flick.contentY = Math.max(0, top)
    }

    function follow(kind, px, py) {
        scroller.kind = kind
        paper.touch(kind, px / unit, paper.toDocument(py) / unit)
        var y = header.height + py - flick.contentY
        scroller.speed = y < Theme.itemSizeLarge ? -1 : y > flick.height - Theme.itemSizeLarge ? 1 : 0
        scroller.px = px
        scroller.py = py
    }

    function tool(id, params) {
        awaited = paper.run(id, params || "{}")
    }

    allowedOrientations: Orientation.Portrait
    backNavigation: !dragging
    onStatusChanged: {
        if (status === PageStatus.Active && !at)
            paper.open(samples + "/" + file, 250)
    }
    onDraggingChanged: {
        scroller.speed = 0
        if (dragging) {
            motion.close()
            return
        }
        paper.touch(5, 0, 0)
        if (!placing)
            wantFold = true
        placing = false
    }

    SilicaFlickable {
        id: flick

        anchors {
            top: parent.top
            bottom: strip.top
        }
        width: parent.width
        clip: true
        contentHeight: header.height + paper.height + motion.reserved - paper.gap
        onHeightChanged: page.reveal()

        PullDownMenu {
            MenuItem {
                text: "Save a copy"
                onClicked: page.tool("save", StandardPaths.documents + "/trial-" + page.file)
            }
        }
        PageHeader {
            id: header

            title: page.file
        }
        Paper {
            id: paper

            y: header.height
            width: page.width
            height: Math.max(1, (state.h || 0) * scaling) + gap
            scaling: page.width / (state.w || 250)
            seen: Qt.rect(0, flick.contentY - y, page.width, flick.height)
            onStateChanged: {
                if (state.selecting && page.wantFold && !page.dragging)
                    motion.openAt(page.lowest(state.marks) * page.unit)
                else if (!state.selecting && motion.open)
                    motion.close()
                page.reveal()
            }

            MouseArea {
                property bool stretching

                function far(x, y) {
                    return Math.abs(x - pressX) > Theme.startDragDistance || Math.abs(y - pressY) > Theme.startDragDistance
                }

                anchors.fill: parent
                preventStealing: stretching
                onClicked: {
                    if (far(mouse.x, mouse.y))
                        return
                    Qt.inputMethod.commit()
                    page.awaited = paper.touch(0, mouse.x / page.unit, paper.toDocument(mouse.y) / page.unit)
                    caretHandle.wanted = true
                    page.type()
                }
                onPressAndHold: {
                    page.rest()
                    stretching = true
                    page.wantFold = false
                    paper.touch(1, mouse.x / page.unit, paper.toDocument(mouse.y) / page.unit)
                }
                onPositionChanged: {
                    if (stretching && far(mouse.x, mouse.y)) {
                        page.follow(6, mouse.x, mouse.y)
                    }
                }
                property real pressX
                property real pressY
                onPressed: {
                    pressX = mouse.x
                    pressY = mouse.y
                }
                onReleased: finish()
                onCanceled: finish()
                function finish() {
                    scroller.speed = 0
                    if (!stretching)
                        return
                    stretching = false
                    page.wantFold = true
                    paper.touch(5, 0, 0)
                }
            }
            Repeater {
                model: page.at ? page.at.marks : []

                Rectangle {
                    x: modelData.x * page.unit
                    y: page.toPage(modelData.y * page.unit)
                    width: modelData.w * page.unit
                    height: modelData.h * page.unit
                    color: Theme.rgba(Theme.highlightBackgroundColor, 0.35)
                }
            }
            Repeater {
                model: page.at ? page.at.composed : []

                Rectangle {
                    x: modelData.x * page.unit
                    y: page.toPage((modelData.y + modelData.h) * page.unit) - height
                    width: modelData.w * page.unit
                    height: Math.max(2, Theme.paddingSmall / 3)
                    color: Theme.highlightBackgroundColor
                }
            }
            Rectangle {
                visible: page.writing && !!page.at && !page.selecting
                x: page.at ? page.at.caret.x * page.unit - width / 2 : 0
                y: page.at ? page.toPage(page.at.caret.y * page.unit) : 0
                width: Math.max(2, Theme.paddingSmall / 3)
                height: page.at ? page.at.caret.h * page.unit : 0
                color: Theme.highlightBackgroundColor
            }
            Fold {
                id: fold

                y: paper.cut
                width: parent.width
                height: paper.gap
                visible: paper.gap > 0
                toolsHeight: Theme.itemSizeMedium + Theme.itemSizeSmall

                TextTools {
                    width: parent.width
                    bold: !!page.at && page.at.bold
                    onType: page.type()
                    onCut: {
                        Clipboard.text = paper.selected()
                        page.tool("text.delete")
                    }
                    onCopy: Clipboard.text = paper.selected()
                    onPaste: page.tool("text.insert", JSON.stringify({ text: Clipboard.text }))
                    onRun: page.tool(id)
                }
            }
            Handle {
                id: caretHandle

                property bool wanted

                space: paper
                visible: held || (wanted && page.writing && !!page.at && !page.selecting)
                x: page.at ? page.at.caret.x * page.unit - width / 2 : 0
                y: page.at ? page.toPage((page.at.caret.y + page.at.caret.h) * page.unit) : 0
                onPressed: {
                    page.placing = true
                    Qt.inputMethod.commit()
                }
                onMovedTo: page.follow(0, px, py)
            }
            Handle {
                id: startHandle

                readonly property var spot: page.at ? (held ? page.at.caret : page.at.start) : null

                space: paper
                above: true
                visible: held || page.selecting
                x: spot ? spot.x * page.unit - width / 2 : 0
                y: spot ? page.toPage(spot.y * page.unit) - height : 0
                onPressed: paper.touch(2, 0, 0)
                onMovedTo: page.follow(4, px, py)
            }
            Handle {
                id: endHandle

                readonly property var spot: page.at ? (held ? page.at.caret : page.at.end) : null

                space: paper
                visible: held || page.selecting
                x: spot ? spot.x * page.unit - width / 2 : 0
                y: spot ? page.toPage(spot.y * page.unit) + spot.h * page.unit : 0
                onPressed: paper.touch(3, 0, 0)
                onMovedTo: page.follow(4, px, py)
            }
            Connections {
                target: paper
                onTyped: caretHandle.wanted = false
            }
        }
        VerticalScrollDecorator {}
    }
    Motion {
        id: motion

        flick: flick
        paper: paper
        fold: fold
        offset: header.height
        room: Screen.height - strip.height
    }
    Timer {
        id: scroller

        property int speed
        property int kind
        property real px
        property real py

        interval: 16
        repeat: true
        running: speed !== 0
        onTriggered: {
            var y = Math.max(0, Math.min(flick.contentHeight - flick.height, flick.contentY + speed * Theme.paddingMedium))
            var moved = y - flick.contentY
            if (moved === 0)
                return
            flick.contentY = y
            py += moved
            paper.touch(kind, px / page.unit, paper.toDocument(py) / page.unit)
        }
    }
    Item {
        id: strip

        anchors.bottom: parent.bottom
        width: parent.width
        height: page.writing || (!!page.at && (page.at.undo || page.at.redo)) ? Theme.itemSizeExtraSmall : 0
        clip: true

        Row {
            anchors.right: parent.right
            height: Theme.itemSizeExtraSmall

            Repeater {
                model: [["Undo", "edit.undo"], ["Redo", "edit.redo"]]

                BackgroundItem {
                    width: name.width + 2 * Theme.paddingLarge
                    height: Theme.itemSizeExtraSmall
                    enabled: !!page.at && (index === 0 ? page.at.undo : page.at.redo)
                    onClicked: {
                        Qt.inputMethod.commit()
                        page.tool(modelData[1])
                    }

                    Label {
                        id: name

                        anchors.centerIn: parent
                        opacity: parent.enabled ? 1 : Theme.opacityLow
                        text: modelData[0]
                    }
                }
            }
        }
    }
}
