// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../home"

Page {
    id: page

    property string title

    signal removal()

    allowedOrientations: Orientation.All

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column

            width: parent.width

            PageHeader {
                title: page.title
            }
            BackgroundItem {
                id: row

                objectName: "remove"
                height: Theme.itemSizeSmall
                onClicked: {
                    page.removal()
                    pageStack.pop()
                }

                Sign {
                    id: sign

                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    name: "list-remove"
                    highlighted: row.highlighted
                }
                Label {
                    anchors {
                        left: sign.right
                        leftMargin: Theme.paddingLarge
                        right: parent.right
                        rightMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    truncationMode: TruncationMode.Fade
                    //% "Remove from list"
                    text: qsTrId("office-recent-forget")
                }
            }
        }
    }
}
