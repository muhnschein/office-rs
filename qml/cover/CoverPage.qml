// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

CoverBackground {
    id: cover

    property bool live: status !== Cover.Inactive
    readonly property Item front: typeof pageStack === "undefined" ? null : pageStack.currentPage
    readonly property Item open: front ? pageStack.find(function(page) { return page.ready !== undefined }) : null
    readonly property bool reading: open !== null && open.ready

    function draw() {
        clear()
        if (live && open && open.ready)
            drawing.setSource(Qt.resolvedUrl("CoverDocument.qml"), {
                document: open.document,
                view: open.view,
                show: front.slides === undefined ? [] : front.slides.slice(front.slides.indexOf(front.current)),
                name: open.fileName
            })
    }

    function clear() {
        if (drawing.item) {
            drawing.item.document = nothing
            drawing.item.view = null
        }
        drawing.source = ""
    }

    onLiveChanged: draw()
    onOpenChanged: draw()
    onReadingChanged: draw()

    Document {
        id: nothing
    }
    CoverHome {
        objectName: "coverHome"
        anchors.fill: parent
        visible: !cover.reading
    }
    Loader {
        id: drawing

        objectName: "coverDocument"
        anchors.fill: parent
    }
}
