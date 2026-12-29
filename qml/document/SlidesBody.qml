// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0

SilicaListView {
    id: body

    property Document document: Document { }
    property string title
    property real zoom: width / Math.max(1, document.pageWidth(0))
    readonly property bool dragging: false

    function show(slide) {
        var page = pageStack.push(Qt.resolvedUrl("../pages/SlidePage.qml"), { document: document, from: slide })
        page.currentChanged.connect(function() { reveal(page.current) })
    }
    function reveal(slide) {
        positionViewAtIndex(slide, ListView.Contain)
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
            Touch {
                objectName: "slideTouch"
                anchors.fill: parent
                onTapped: body.show(index)
            }
        }
        Item {
            width: parent.width
            height: Theme.itemSizeExtraSmall

            Label {
                x: Theme.horizontalPageMargin
                anchors.verticalCenter: parent.verticalCenter
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.secondaryColor
                text: index + 1
            }
            Label {
                objectName: "hasNotes"
                anchors {
                    right: parent.right
                    rightMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                visible: body.document.notes(index).length > 0
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.secondaryColor
                //% "Notes"
                text: qsTrId("office-slide-notes")
            }
        }
    }

    VerticalScrollDecorator { }
}
