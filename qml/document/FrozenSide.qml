// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: side

    property bool upright
    property bool wanted
    property bool stirred
    property bool ready
    property bool fades
    property real size
    property real zoom
    property real leastZoom
    property real view
    property real along
    property real full
    property real room
    property real namesSize
    property var linesBetween
    readonly property real most: room * 0.6
    readonly property bool possible: size > 0 && size * leastZoom <= most
    readonly property bool fits: wanted && possible && size * zoom <= most
    readonly property bool awake: fits && (view > 0 || stirred)
    readonly property bool passed: awake && view > 0 && strip.opacity > 0.5
    readonly property bool covering: possible && strip.opacity > 0 && (view > 0 || !wanted)
    readonly property bool live: awake || covering
    readonly property alias strength: strip.opacity
    readonly property real length: Math.round(Math.min(size * zoom, most))
    readonly property real taken: passed ? length : 0
    readonly property real solid: covering && strip.opacity === 1 ? covered : 0
    readonly property real covered: rest.last("length", function() { return length })

    function toPaper(place) {
        return passed && place - view < length ? place - view : place
    }

    onAwakeChanged: {
        if (awake)
            return
        fades = !wanted || view > 0
        ready = false
    }

    Rest {
        id: rest

        live: side.live
    }
    Item {
        id: strip

        width: side.upright ? side.namesSize : side.covered
        height: side.upright ? side.covered : side.namesSize
        x: side.upright ? -width : 0
        y: side.upright ? 0 : -height
        opacity: side.ready ? 1 : 0

        Behavior on opacity {
            enabled: side.fades

            FadeAnimation {}
        }

        Loader {
            anchors.fill: parent
            active: side.possible
            visible: side.passed
            sourceComponent: LineNames {
                objectName: side.upright ? "frozenNumbers" : "frozenLetters"
                upright: side.upright
                zoom: rest.last("zoom", function() { return side.zoom })
                leastZoom: side.leastZoom
                longest: side.size * side.leastZoom
                usual: 0
                linesBetween: side.live ? function(from, to) {
                    return side.linesBetween(from, to).filter(function(line) { return line.start < side.size })
                } : null
            }
        }
    }
    Rectangle {
        readonly property real place: side.length + Math.max(0, -side.view) - thickness
        readonly property real thickness: Math.max(2, Math.round(Theme.paddingSmall / 3))
        readonly property real begin: Math.max(0, -side.along)
        readonly property real reach: Math.max(0, Math.min(side.upright ? side.width : side.height, side.full - side.along) - begin)

        objectName: side.upright ? "frozenRowsEdge" : "frozenColumnsEdge"
        x: side.upright ? begin : place
        y: side.upright ? place : begin
        width: side.upright ? reach : thickness
        height: side.upright ? thickness : reach
        visible: side.possible && opacity > 0
        opacity: side.fits ? 1 : 0
        color: Theme.colorScheme === Theme.DarkOnLight ? Theme.highlightColor : Theme.highlightDimmerColor

        Behavior on opacity { FadeAnimation {} }
    }
}
