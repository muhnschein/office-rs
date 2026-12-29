// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0

Item {
    id: body

    property Document document
    property int slide
    property bool upright
    readonly property var notes: document && document.revision > 0 ? document.notes(slide) : []
    readonly property bool withNotes: upright && notes.length > 0
    readonly property real above: Math.max(Theme.itemSizeExtraSmall, Screen.topCutout.height)
    readonly property real room: withNotes ? height / 2 : height

    readonly property bool readingNotes: reading.pressed || list.dragging

    signal tapped()

    Touch {
        objectName: "touch"
        anchors.fill: parent
        onTapped: body.tapped()
    }

    Paper {
        id: paper

        objectName: "paper"
        x: Math.round((parent.width - width) / 2)
        y: body.withNotes ? body.above : Math.round((parent.height - height) / 2)
        width: Math.min(parent.width, fullWidth)
        height: Math.min(parent.height, fullHeight)
        document: body.document
        page: body.slide
        zoom: body.document && body.document.revision > 0 ? Math.min(body.width / body.document.pageWidth(body.slide), body.room / body.document.pageHeight(body.slide)) : 0
    }

    SilicaListView {
        id: list

        objectName: "notes"
        y: paper.y + paper.height
        width: parent.width
        height: parent.height - y
        visible: body.withNotes
        interactive: contentHeight > height
        clip: true
        model: body.withNotes ? body.notes : []
        header: Item {
            width: 1
            height: Theme.paddingLarge
        }
        footer: Item {
            width: 1
            height: Theme.itemSizeLarge
        }
        delegate: Item {
            width: list.width
            height: paragraph.height + Theme.paddingMedium

            Label {
                id: paragraph

                objectName: "paragraph"

                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                font.pixelSize: Theme.fontSizeLarge
                text: modelData
            }
        }

        Touch {
            id: reading

            objectName: "reading"
            parent: list.contentItem
            y: list.contentY
            z: -1
            width: list.width
            height: list.height
            onTapped: body.tapped()
        }
        VerticalScrollDecorator { flickable: list }
    }

    OpacityRampEffect {
        sourceItem: list
        enabled: list.visible && !list.atYEnd
        direction: OpacityRamp.TopToBottom
        slope: 8
        offset: 1 - 1 / slope
    }
}
