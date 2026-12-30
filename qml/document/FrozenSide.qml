// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: side

    property bool upright
    property bool wanted
    property real size
    property real zoom
    property real leastZoom
    property real view
    property real room
    property real beyond
    property real namesSize
    property var linesBetween
    readonly property real most: room * 0.6
    readonly property bool possible: size > 0 && size * leastZoom <= most
    readonly property bool held: wanted && possible && size * zoom <= most
    readonly property bool passed: held && view > 0
    readonly property bool covering: possible && opacity > 0 && (view > 0 || !held)
    readonly property real length: Math.round(Math.min(size * zoom, most))
    readonly property real taken: passed ? length : 0

    function toPaper(place) {
        return passed && place - view < length ? place - view : place
    }

    opacity: held ? 1 : 0

    Behavior on opacity { FadeAnimation {} }

    Loader {
        x: side.upright ? -side.namesSize : 0
        y: side.upright ? 0 : -side.namesSize
        width: side.upright ? side.namesSize : side.length
        height: side.upright ? side.length : side.namesSize
        active: side.possible
        visible: side.passed
        sourceComponent: LineNames {
            objectName: side.upright ? "frozenNumbers" : "frozenLetters"
            upright: side.upright
            zoom: side.zoom
            leastZoom: side.leastZoom
            linesBetween: side.linesBetween
        }
    }
    Rectangle {
        readonly property real place: side.length + Math.max(0, -side.view) - thickness
        readonly property real thickness: Math.max(2, Math.round(Theme.paddingSmall / 3))

        objectName: side.upright ? "frozenRowsEdge" : "frozenColumnsEdge"
        x: side.upright ? 0 : place
        y: side.upright ? place : 0
        z: 1
        width: side.upright ? side.beyond : thickness
        height: side.upright ? thickness : side.beyond
        visible: side.possible
        color: Theme.highlightDimmerColor
    }
}
