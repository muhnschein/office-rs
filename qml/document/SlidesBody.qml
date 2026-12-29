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

    objectName: "slides"
    model: document.pageCount
    header: Column {
        width: body.width

        PageHeader {
            objectName: "slidesHeader"
            title: body.title
            //% "%n slides"
            description: qsTrId("office-document-slides", body.document.pageCount)
        }
        FileNote {
            note: body.document.note
        }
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
