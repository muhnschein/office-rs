// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

Page {
    id: page

    property string notices: "/usr/share/harbour-alcedo/licenses/crates.txt"

    allowedOrientations: Orientation.All

    SilicaListView {
        id: list

        objectName: "parts"
        anchors.fill: parent
        model: App.parts(page.notices)
        header: PageHeader {
            title: qsTrId("office-about-parts")
        }
        delegate: BackgroundItem {
            id: row

            width: list.width
            height: Theme.itemSizeMedium
            onClicked: pageStack.push(Qt.resolvedUrl("PartPage.qml"), { notices: page.notices, number: index, part: modelData })

            Column {
                anchors.verticalCenter: parent.verticalCenter
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin

                Label {
                    width: parent.width
                    truncationMode: TruncationMode.Fade
                    color: row.highlighted ? Theme.highlightColor : Theme.primaryColor
                    text: modelData.name + " " + modelData.version
                }
                Label {
                    width: parent.width
                    truncationMode: TruncationMode.Fade
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: row.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
                    text: modelData.licence
                }
            }
        }

        VerticalScrollDecorator { }
    }
}
