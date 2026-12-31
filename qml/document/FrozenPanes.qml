// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

Item {
    id: panes

    property Paper paper
    property Item flick
    property Item letters
    property Item numbers
    property bool wanted
    property bool stirred
    property real leastZoom
    property real roomAcross
    property real roomDown
    property var papers: [null, null, null]
    readonly property Document document: paper ? paper.document : null
    readonly property var size: document && paper.revision > 0 ? document.frozen(paper.page) : ({})
    readonly property bool there: size.width !== undefined
    readonly property bool live: there && (wanted || rows.covering || columns.covering)
    readonly property real rowsTaken: rows.taken
    readonly property real columnsTaken: columns.taken
    readonly property real rowsKept: rows.fits ? rows.length : 0
    readonly property real columnsKept: columns.fits ? columns.length : 0
    readonly property real rowsSolid: rows.solid
    readonly property real columnsSolid: columns.solid
    readonly property real zoom: seen.last("zoom", function() { return paper.zoom })
    readonly property real viewX: seen.last("viewX", function() { return flick.contentX })
    readonly property real viewY: seen.last("viewY", function() { return flick.contentY })
    readonly property real fullWidth: seen.last("fullWidth", function() { return paper.fullWidth })
    readonly property real fullHeight: seen.last("fullHeight", function() { return paper.fullHeight })

    function toPaper(px, py) {
        return Qt.point(columns.toPaper(px), rows.toPaper(py))
    }

    function holdsColumn(area) {
        return columns.passed && area.x < size.width
    }

    function fits(area) {
        return area.x * paper.zoom <= columns.most && area.y * paper.zoom <= rows.most
    }

    function settle() {
        var corner = parts.itemAt(2)
        if (!corner || corner.awake && !corner.ready)
            return
        if (rows.awake && parts.itemAt(0).ready)
            rows.ready = true
        if (columns.awake && parts.itemAt(1).ready)
            columns.ready = true
    }

    Rest {
        id: seen

        live: panes.live
    }
    Repeater {
        id: parts

        model: 3

        Loader {
            id: part

            readonly property bool above: index !== 1
            readonly property bool beside: index !== 0
            readonly property bool awake: (!above || rows.awake) && (!beside || columns.awake)
            readonly property bool live: awake || visible
            readonly property bool ready: awake && !!item && item.filled

            objectName: ["frozenRows", "frozenColumns", "frozenCorner"][index]
            x: beside ? 0 : columns.solid
            y: above ? 0 : rows.solid
            width: beside ? columns.covered : rest.last("width", function() { return panes.width }) - x
            height: above ? rows.covered : rest.last("height", function() { return panes.height }) - y
            active: (!above || rows.possible) && (!beside || columns.possible)
            visible: (!above || rows.covering) && (!beside || columns.covering)
            opacity: (above ? rows.strength : 1) * (beside ? columns.strength : 1)
            onItemChanged: {
                var all = panes.papers.slice()
                all[index] = item
                panes.papers = all
            }
            onReadyChanged: panes.settle()
            onAwakeChanged: panes.settle()

            Rest {
                id: rest

                live: part.live
            }

            sourceComponent: Paper {
                document: panes.document
                resting: !part.live
                revision: rest.last("revision", function() { return panes.paper.revision })
                page: rest.last("page", function() { return panes.paper.page })
                zoom: rest.last("zoom", function() { return panes.zoom })
                zooming: part.live && panes.paper.zooming
                viewX: part.beside ? 0 : rest.last("viewX", function() { return panes.viewX }) + part.x
                viewY: part.above ? 0 : rest.last("viewY", function() { return panes.viewY }) + part.y
                stillAcross: part.beside
                stillDown: part.above
                gapAt: rest.last("gapAt", function() { return panes.paper.gapAt })
                gapSize: rest.last("gapSize", function() { return panes.paper.gapSize })
            }
        }
    }
    FrozenSide {
        id: rows

        anchors.fill: parent
        upright: true
        wanted: panes.wanted
        stirred: panes.stirred
        size: panes.size.height || 0
        zoom: panes.zoom
        leastZoom: panes.leastZoom
        view: panes.viewY
        along: panes.viewX
        full: panes.fullWidth
        room: panes.roomDown
        namesSize: panes.numbers ? panes.numbers.width : 0
        linesBetween: panes.numbers ? panes.numbers.linesBetween : null
    }
    FrozenSide {
        id: columns

        anchors.fill: parent
        wanted: panes.wanted
        stirred: panes.stirred
        size: panes.size.width || 0
        zoom: panes.zoom
        leastZoom: panes.leastZoom
        view: panes.viewX
        along: panes.viewY
        full: panes.fullHeight
        room: panes.roomAcross
        namesSize: panes.letters ? panes.letters.height : 0
        linesBetween: panes.letters ? panes.letters.linesBetween : null
    }
}
