// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import OfficeRs 1.0

Item {
    id: paper

    property Document document
    property int page
    property real zoom
    property bool zooming
    property bool wide
    property real viewX
    property real viewY
    property real gapAt
    property real gapSize
    readonly property int revision: document ? document.revision : 0
    readonly property bool open: revision > 0
    readonly property real fullWidth: document && revision > 0 ? Math.ceil(document.pageWidth(page) * zoom) : 0
    readonly property real fullHeight: document && revision > 0 ? Math.ceil(document.pageHeight(page) * zoom) : 0

    clip: true

    Rectangle {
        x: paper.wide ? 0 : -paper.viewX
        y: -paper.viewY
        width: paper.wide ? paper.width : paper.fullWidth
        height: paper.gapSize > 0 ? paper.gapAt : paper.fullHeight
    }
    Rectangle {
        x: paper.wide ? 0 : -paper.viewX
        y: paper.gapAt + paper.gapSize - paper.viewY
        width: paper.wide ? paper.width : paper.fullWidth
        height: paper.fullHeight - paper.gapAt
        visible: paper.gapSize > 0
    }
    PageView {
        anchors.fill: parent
        document: paper.open ? paper.document.number : 0
        revision: paper.revision
        page: paper.page
        zoom: paper.zoom
        zooming: paper.zooming
        viewX: paper.viewX
        viewY: paper.viewY
        gapAt: paper.gapAt
        gapHeight: paper.gapSize
    }
}
