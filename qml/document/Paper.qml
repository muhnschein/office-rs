// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

Item {
    id: paper

    property Document document
    property int page
    property real zoom
    property bool zooming
    property bool wide
    property real leastHeight
    property real viewX
    property real viewY
    property bool resting
    property bool stillAcross
    property bool stillDown
    property real gapAt
    property real gapSize
    property real shownGapAt: gapAt
    property int revision: document ? document.revision : 0
    property alias filled: view.filled
    readonly property bool open: revision > 0
    readonly property real fullWidth: document && revision > 0 ? Math.ceil(document.pageWidth(page) * zoom) : 0
    readonly property real fullHeight: document && revision > 0
                                       ? Math.max(leastHeight, Math.ceil(document.pageHeight(page) * zoom)) : 0

    signal whole(int revision)

    clip: true

    Rectangle {
        x: paper.wide ? 0 : -paper.viewX
        y: -paper.viewY
        width: paper.wide ? paper.width : paper.fullWidth
        height: paper.gapSize > 0 ? paper.shownGapAt : paper.fullHeight
    }
    Rectangle {
        x: paper.wide ? 0 : -paper.viewX
        y: paper.shownGapAt + paper.gapSize - paper.viewY
        width: paper.wide ? paper.width : paper.fullWidth
        height: paper.fullHeight - paper.shownGapAt
        visible: paper.gapSize > 0
    }
    PageView {
        id: view

        objectName: "view"
        anchors.fill: parent
        document: paper.open ? paper.document.number : 0
        revision: paper.revision
        page: paper.page
        zoom: paper.zoom
        zooming: paper.zooming
        viewX: paper.viewX
        viewY: paper.viewY
        resting: paper.resting
        stillAcross: paper.stillAcross
        stillDown: paper.stillDown
        gapAt: paper.gapAt
        gapHeight: paper.gapSize
        onWhole: paper.whole(revision)
    }
}
