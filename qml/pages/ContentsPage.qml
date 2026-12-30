// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: contents

    property string fileName
    property Item text
    readonly property var titles: visible && text && text.revision >= 0 ? text.titles() : []
    readonly property int current: titles.length > 0 ? text.titleInView(titles) : -1
    readonly property int leastLevel: titles.reduce(function(least, title) { return Math.min(least, title.level) }, 9)

    signal chosen(int index)

    allowedOrientations: Orientation.All

    SilicaListView {
        id: list

        objectName: "titles"
        anchors.fill: parent
        model: contents.titles
        onModelChanged: {
            var now = contents.text ? contents.text.titleInView(contents.titles) : -1
            if (now >= 0)
                positionViewAtIndex(now, ListView.Center)
        }
        header: PageHeader {
            //% "Contents"
            title: qsTrId("office-contents")
            description: contents.fileName
        }
        delegate: BackgroundItem {
            id: row

            readonly property bool lit: highlighted || index === contents.current
            readonly property int depth: Math.min(modelData.level - contents.leastLevel, 4)

            objectName: "title" + index
            onClicked: contents.chosen(index)

            Label {
                x: Theme.horizontalPageMargin + row.depth * Theme.paddingLarge * 2
                width: parent.width - x - Theme.horizontalPageMargin
                anchors.verticalCenter: parent.verticalCenter
                truncationMode: TruncationMode.Fade
                textFormat: Text.PlainText
                font.pixelSize: row.depth > 0 ? Theme.fontSizeSmall : Theme.fontSizeMedium
                color: row.lit ? Theme.highlightColor : Theme.primaryColor
                text: modelData.text
            }
        }

        ViewPlaceholder {
            objectName: "noTitles"
            enabled: contents.visible && contents.titles.length === 0
            //% "No headings"
            text: qsTrId("office-contents-none")
            //% "When a document has headings, they are listed here and a tap takes you there"
            hintText: qsTrId("office-contents-none-hint")
        }
        VerticalScrollDecorator { }
    }
}
