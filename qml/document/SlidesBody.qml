// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0

SilicaListView {
    id: body

    property Document document
    property string title
    property real zoom: width / Math.max(1, document.pageWidth(0))
    readonly property bool dragging: false

    objectName: "slides"
    model: document.pageCount
    header: PageHeader {
        title: body.title
        //% "%n slides"
        description: qsTrId("office-document-slides", body.document.pageCount)
    }
    delegate: Column {
        width: body.width

        Paper {
            objectName: "slide"
            width: parent.width
            height: fullHeight
            document: body.document
            page: index
            zoom: body.zoom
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
