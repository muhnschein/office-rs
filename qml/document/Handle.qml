// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

MouseArea {
    id: handle

    property Item space
    property Item motion
    property var area
    property var other
    property real zoom
    property bool above
    property real inset
    property real grabX
    property real grabY
    property bool held
    property point finger
    property real startX
    property real startY
    property bool dragged
    property color ink: Theme.darkPrimaryColor
    property var window
    property real room: Theme.itemSizeSmall
    property bool bare
    property bool eager
    property bool thin: held
    property bool kept
    readonly property var travelled: enlarger.ready ? enlarger.travelled : undefined
    readonly property real size: Math.round(Theme.iconSizeSmall / 4) * 2
    readonly property real overlap: bare ? length : Math.max(Theme.paddingMedium, (length + size) / 2)
    readonly property real edge: above ? height - overlap : overlap
    readonly property real middle: above ? edge + length / 2 : edge - length / 2
    readonly property real length: area ? area.height * zoom : 0

    signal taken(real px, real py)
    signal movedTo(real px, real py)
    signal tapped()
    signal missed(real px, real py)
    signal stayed(real px, real py)
    signal stretched(real px, real py)

    function line(x, y) {
        var point = mapToItem(space, x, y)
        return Qt.point(point.x - grabX, point.y - grabY + (above ? Theme.paddingMedium : -Theme.paddingMedium))
    }
    function appear() {
        arrival.restart()
    }
    function lineArea() {
        var height = Math.min(length, Theme.itemSizeSmall)
        return { x: width / 2, y: middle - height / 2, height: height }
    }
    function reaches(x, y) {
        var beside = other && Math.abs(other.y - area.y) < Math.max(area.height, other.height) / 2
        var inwards = (x - width / 2) * (beside ? other.x < area.x ? -1 : 1 : above ? 1 : -1)
        var reach = beside ? Math.min(Theme.paddingLarge, Math.abs(other.x - area.x) * zoom / 2) : Theme.paddingLarge
        return bare || (above ? y < edge : y > edge) || inwards <= reach
    }
    function isOn(x, y) {
        return Math.abs(x - width / 2) <= Theme.paddingMedium && y <= edge + Theme.paddingMedium
    }
    function isNear(x, y) {
        var top = edge - (above ? 0 : length)
        return Math.abs(x - width / 2) < Theme.itemSizeExtraSmall / 2
                && y > top && y < top + Math.max(length, Theme.itemSizeExtraSmall)
    }
    function take(x, y) {
        grabX = x - width / 2 + (above ? -inset : inset)
        grabY = y - edge
        startX = x
        startY = y
        dragged = false
        if (eager && isNear(x, y))
            begin(x, y)
    }
    function begin(x, y) {
        var from = line(x, y)
        finger = mapToItem(space, x, y)
        dragged = true
        taken(from.x, from.y)
        if (enlarger.ready)
            enlarger.start(handle, Qt.point(x, y), lineArea())
        held = true
    }
    function move(x, y) {
        if (!dragged && Math.max(Math.abs(x - startX), Math.abs(y - startY)) < Theme.startDragDistance)
            return
        if (kept) {
            var to = mapToItem(space, x, y)
            stretched(to.x, to.y)
            return
        }
        if (!dragged)
            begin(startX, startY)
        if (enlarger.settling)
            return
        if (enlarger.ready) {
            var place = enlarger.follow(handle, Qt.point(x, y), lineArea())
            finger = mapToItem(space, place.x, place.y)
            movedTo(finger.x, finger.y - enlarger.lifted)
            return
        }
        var at = line(x, y)
        finger = mapToItem(space, x, y)
        movedTo(at.x, at.y)
    }
    function stay(x, y) {
        if (!bare || dragged)
            return
        var point = mapToItem(space, x, y)
        kept = true
        startX = x
        startY = y
        stayed(point.x, point.y)
    }
    function click(x, y) {
        if (dragged)
            return
        var point = mapToItem(space, x, y)
        if (bare && isOn(x, y))
            tapped()
        else
            missed(point.x, point.y)
    }

    x: area ? area.x * zoom - width / 2 : 0
    y: area ? motion.toView(area.y * zoom) + (above ? 0 : length) - edge : 0
    width: Theme.itemSizeSmall
    height: bare ? Math.max(length, Theme.itemSizeExtraSmall) : room + overlap
    preventStealing: true
    onPressed: {
        mouse.accepted = reaches(mouse.x, mouse.y)
        if (mouse.accepted)
            take(mouse.x, mouse.y)
    }
    onPositionChanged: move(mouse.x, mouse.y)
    onPressedChanged: {
        if (pressed)
            return
        held = false
        kept = false
    }
    onPressAndHold: stay(mouse.x, mouse.y)
    onClicked: click(mouse.x, mouse.y)

    Enlarger {
        id: enlarger

        window: handle.window
        active: handle.held
    }
    Rectangle {
        id: dot

        property real slide

        objectName: "dot"
        x: Math.round((handle.width - width) / 2) + slide
        y: Math.round(handle.middle - height / 2)
        width: handle.size
        height: width
        radius: width / 2
        visible: !handle.bare
        color: handle.ink

        states: State {
            name: "line"
            when: handle.thin

            PropertyChanges {
                target: dot
                width: 2
                height: handle.length
                radius: 0
            }
        }
        transitions: Transition {
            to: "line"
            reversible: true

            SequentialAnimation {
                NumberAnimation { property: "width"; duration: 100 }
                PropertyAction { property: "radius" }
                NumberAnimation { property: "height"; duration: 100 }
            }
        }
        ParallelAnimation {
            id: arrival

            FadeAnimation {
                target: dot
                from: 0
                to: 1
            }
            NumberAnimation {
                target: dot
                property: "slide"
                from: handle.above ? -Theme.itemSizeExtraLarge : Theme.itemSizeExtraLarge
                to: 0
                duration: 200
                easing.type: Easing.InOutQuad
            }
        }
    }
}
