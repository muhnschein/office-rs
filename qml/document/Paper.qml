// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Kirjo 1.0

Item {
    id: paper

    property Document document
    property int page
    property real zoom
    property real viewX
    property real viewY
    property real gapAt
    property real gapSize
    readonly property bool open: !!document && document.revision > 0
    readonly property real fullWidth: open && document.revision ? Math.ceil(document.pageWidth(page) * zoom) : 0
    readonly property real fullHeight: open && document.revision ? Math.ceil(document.pageHeight(page) * zoom) : 0

    clip: true

    Rectangle {
        x: -paper.viewX
        y: -paper.viewY
        width: paper.fullWidth
        height: paper.gapSize > 0 ? paper.gapAt : paper.fullHeight
    }
    Rectangle {
        x: -paper.viewX
        y: paper.gapAt + paper.gapSize - paper.viewY
        width: paper.fullWidth
        height: paper.fullHeight - paper.gapAt
        visible: paper.gapSize > 0
    }
    PageView {
        anchors.fill: parent
        document: paper.open ? paper.document.number : 0
        revision: paper.open ? paper.document.revision : 0
        page: paper.page
        zoom: paper.zoom
        viewX: paper.viewX
        viewY: paper.viewY
        gapAt: paper.gapAt
        gapHeight: paper.gapSize
    }
}
