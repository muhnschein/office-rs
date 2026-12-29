// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

SilicaListView {
    id: body

    property Document document: Document { }
    property string title
    property real zoom: width / Math.max(1, document.pageWidth(0))
    readonly property bool dragging: false

    function position() {
        var slide = itemAt(0, contentY)
        if (!slide)
            return { page: 0, x: 0, y: 0 }
        var at = indexAt(0, contentY)
        var above = contentY - slide.y
        var shown = slide.height - above
        var shownBelow = Math.min(slide.height, height - shown)
        var next = above > slide.height / 2 && at + 1 < count && shownBelow >= shown
        return { page: next ? at + 1 : at, x: 0, y: (next ? above - slide.height : above) / zoom }
    }

    function moveTo(slide, x, y) {
        if (slide === 0 && y <= 0) {
            positionViewAtBeginning()
            return
        }
        positionViewAtIndex(slide, ListView.Beginning)
        var top = itemAt(0, contentY)
        if (!top)
            return
        var wanted = top.y + (slide - indexAt(0, contentY)) * top.height + y * zoom
        contentY = Math.max(originY, Math.min(originY + contentHeight - height, wanted))
    }

    objectName: "slides"
    model: document.pageCount
    header: PageHeader {
        title: body.title
        //% "%n slides"
        description: qsTrId("office-document-slides", body.document.pageCount)
    }
    delegate: Column {
        id: slide

        width: body.width

        Item {
            width: parent.width
            height: paper.fullHeight

            Paper {
                id: paper

                objectName: "slide"
                y: Math.max(0, Math.min(fullHeight, Math.floor(body.contentY - slide.y)))
                width: parent.width
                height: Math.max(0, Math.min(fullHeight, Math.ceil(body.contentY + body.height - slide.y)) - y)
                document: body.document
                page: index
                zoom: body.zoom
                viewY: y
            }
        }
        Label {
            x: Theme.horizontalPageMargin
            height: Theme.itemSizeExtraSmall
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: Theme.fontSizeExtraSmall
            color: Theme.secondaryColor
            text: index + 1
        }
    }

    VerticalScrollDecorator { }
}
