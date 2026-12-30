// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../home"

Page {
    id: page

    property string title
    property bool unsaved

    signal removal()
    signal saving()
    signal discarding()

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
            ActionRow {
                objectName: "saveFiles"
                visible: page.unsaved
                sign: "save"
                text: qsTrId("office-leave-save")
                onClicked: {
                    page.saving()
                    pageStack.pop()
                }
            }
            ActionRow {
                objectName: "discard"
                visible: page.unsaved
                sign: "discard"
                text: qsTrId("office-leave-discard")
                onClicked: page.discarding()
            }
            ActionRow {
                objectName: "remove"
                visible: !page.unsaved
                sign: "list-remove"
                //% "Remove from list"
                text: qsTrId("office-recent-forget")
                onClicked: {
                    page.removal()
                    pageStack.pop()
                }
            }
        }
    }
}
