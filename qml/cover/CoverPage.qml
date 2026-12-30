// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

CoverBackground {
    id: cover

    property bool live: status !== Cover.Inactive
    readonly property Item front: typeof pageStack === "undefined" ? null : pageStack.currentPage
    readonly property Item open: front ? pageStack.find(function(page) { return page.fileName !== undefined }) : null
    readonly property bool reading: open !== null && open.ready

    function draw() {
        if (live && open && open.ready)
            drawing.setSource(Qt.resolvedUrl("CoverDocument.qml"), {
                document: open.document,
                view: open.view,
                slide: front.current === undefined ? -1 : front.current,
                title: open.fileName
            })
        else
            drawing.source = ""
    }

    onLiveChanged: draw()
    onOpenChanged: draw()
    onReadingChanged: draw()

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
