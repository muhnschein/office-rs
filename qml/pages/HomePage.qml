// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import OfficeRs 1.0

Page {
    id: page

    property string picked

    function openPicked() {
        if (status !== PageStatus.Active || picked.length === 0)
            return
        var file = picked
        picked = ""
        pageStack.push(Qt.resolvedUrl("DocumentPage.qml"), { fileName: file })
    }

    allowedOrientations: Orientation.All
    onStatusChanged: openPicked()

    Component {
        id: picker

        FilePickerPage {
            nameFilters: App.fileFilters
            onSelectedContentPropertiesChanged: page.picked = selectedContentProperties.fileName
        }
    }

    SilicaFlickable {
        anchors.fill: parent

        PullDownMenu {
            MenuItem {
                //% "About"
                text: qsTrId("office-home-menu-about")
                onClicked: pageStack.push(Qt.resolvedUrl("AboutPage.qml"))
            }
            MenuItem {
                //% "Open document"
                text: qsTrId("office-home-menu-open")
                onClicked: pageStack.push(picker)
            }
        }

        PageHeader {
            title: qsTrId("office-app-name")
        }

        ViewPlaceholder {
            enabled: true
            //% "No document open"
            text: qsTrId("office-home-empty")
            //% "Pull down to open a document"
            hintText: qsTrId("office-home-empty-hint")
        }
    }
}
