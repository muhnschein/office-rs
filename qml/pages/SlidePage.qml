// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Nemo.KeepAlive 1.2
import Alcedo 1.0
import "../document"

FullscreenContentPage {
    id: slidePage

    property Document document: Document { }
    property int from
    property var slides: []
    property bool barOpen
    readonly property real gap: 2 * Math.round(Theme.paddingLarge / 2)
    readonly property int current: slides.length > 0 ? slides[pager.currentIndex] : from
    readonly property bool lost: status === PageStatus.Active && document.status !== "ready"

    allowedOrientations: Orientation.All
    showNavigationIndicator: false
    backNavigation: !(pager.currentItem && pager.currentItem.readingNotes)
    onLostChanged: if (lost) pageStack.pop()

    Component.onCompleted: {
        slides = document.showFrom(from)
        pager.moveTo(slides.indexOf(from), PagedView.Immediate)
    }

    DisplayBlanking {
        preventBlanking: slidePage.status === PageStatus.Active && Qt.application.active
    }

    PagedView {
        id: pager

        objectName: "pager"
        anchors {
            fill: parent
            leftMargin: -slidePage.gap / 2
            rightMargin: -slidePage.gap / 2
        }
        wrapMode: PagedView.NoWrap
        model: slidePage.slides
        delegate: SlideWithNotes {
            width: slidePage.width
            height: PagedView.contentHeight
            document: slidePage.document
            slide: modelData
            upright: slidePage.isPortrait
            onTapped: slidePage.barOpen = !slidePage.barOpen
        }
    }

    Fingers {
        anchors.fill: parent
        slack: Theme.startDragDistance
    }

    SlideBar {
        objectName: "bar"
        anchors.bottom: parent.bottom
        width: parent.width
        open: slidePage.barOpen
        //% "Slide %1 of %2"
        text: qsTrId("office-slide-position").arg(slidePage.current + 1).arg(slidePage.document ? slidePage.document.pageCount : 0)
        onClosed: pageStack.pop()
    }
}
