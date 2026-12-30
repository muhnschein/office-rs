// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Kirjo 1.0

Item {
    id: panes

    property Paper paper
    property Item letters
    property Item numbers
    property bool wanted
    property real leastZoom
    property real roomAcross
    property real roomDown
    readonly property Document document: paper.document
    readonly property var size: paper.revision > 0 ? document.frozen(paper.page) : ({})
    readonly property bool there: size.width !== undefined
    readonly property real rowsTaken: rows.taken
    readonly property real columnsTaken: columns.taken

    function toPaper(px, py) {
        return Qt.point(columns.toPaper(px), rows.toPaper(py))
    }

    function holdsRow(area) {
        return rows.passed && area.y < size.height
    }

    function holdsColumn(area) {
        return columns.passed && area.x < size.width
    }

    Repeater {
        model: 3

        Loader {
            id: part

            readonly property bool above: index !== 1
            readonly property bool beside: index !== 0

            objectName: ["frozenRows", "frozenColumns", "frozenCorner"][index]
            width: beside ? columns.length : panes.width
            height: above ? rows.length : panes.height
            active: (!above || rows.possible) && (!beside || columns.possible)
            visible: (!above || rows.covering) && (!beside || columns.covering)
            opacity: (above ? rows.opacity : 1) * (beside ? columns.opacity : 1)
            sourceComponent: Paper {
                document: panes.document
                page: panes.paper.page
                zoom: panes.paper.zoom
                zooming: panes.paper.zooming
                viewX: part.beside ? 0 : panes.paper.viewX
                viewY: part.above ? 0 : panes.paper.viewY
                stillAcross: part.beside
                stillDown: part.above
                gapAt: panes.paper.gapAt
                gapSize: panes.paper.gapSize
            }
        }
    }
    FrozenSide {
        id: rows

        upright: true
        wanted: panes.wanted
        size: panes.size.height || 0
        zoom: panes.paper.zoom
        leastZoom: panes.leastZoom
        view: panes.paper.viewY
        room: panes.roomDown
        beyond: Math.min(panes.width, panes.paper.fullWidth - panes.paper.viewX)
        namesSize: panes.numbers.width
        linesBetween: panes.numbers.linesBetween
    }
    FrozenSide {
        id: columns

        wanted: panes.wanted
        size: panes.size.width || 0
        zoom: panes.paper.zoom
        leastZoom: panes.leastZoom
        view: panes.paper.viewX
        room: panes.roomAcross
        beyond: Math.min(panes.height, panes.paper.fullHeight - panes.paper.viewY)
        namesSize: panes.letters.height
        linesBetween: panes.letters.linesBetween
    }
}
