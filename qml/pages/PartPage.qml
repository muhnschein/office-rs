// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

Page {
    id: page

    property string notices
    property int number
    property var part: ({ name: "", version: "", licence: "", source: "" })

    allowedOrientations: Orientation.All

    SilicaListView {
        id: list

        objectName: "text"
        anchors.fill: parent
        model: App.partText(page.notices, page.number)
        onOriginYChanged: {
            if (page.status !== PageStatus.Active)
                contentY = originY
        }
        header: Column {
            width: parent.width

            PageHeader {
                objectName: "partHeader"
                title: page.part.name + " " + page.part.version
                description: page.part.licence
            }
            ValueButton {
                objectName: "partSource"
                visible: page.part.source.length > 0
                width: parent.width
                //% "Source code"
                label: qsTrId("office-part-source")
                description: page.part.source
                onClicked: Qt.openUrlExternally(page.part.source)
            }
        }
        delegate: Label {
            x: Theme.horizontalPageMargin
            width: list.width - 2 * Theme.horizontalPageMargin
            bottomPadding: Theme.paddingMedium
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            font.pixelSize: Theme.fontSizeSmall
            color: Theme.highlightColor
            text: modelData
        }

        VerticalScrollDecorator { }
    }
}
