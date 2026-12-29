// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import Kirjo 1.0

Page {
    id: page

    property var picked

    function openOnceActive(path, fileName, operation) {
        picked = { path: path, fileName: fileName, operation: operation }
        openLater.restart()
    }

    function openPicked() {
        if (status !== PageStatus.Active || !picked)
            return
        var file = picked
        picked = undefined
        pageStack.push(Qt.resolvedUrl("DocumentPage.qml"), { path: file.path, fileName: file.fileName }, file.operation)
    }

    allowedOrientations: Orientation.All
    onStatusChanged: openLater.restart()

    Timer {
        id: openLater

        interval: 0
        onTriggered: page.openPicked()
    }

    Component {
        id: picker

        FilePickerPage {
            nameFilters: App.fileFilters
            onSelectedContentPropertiesChanged: {
                var file = selectedContentProperties
                page.openOnceActive(file.filePath, file.fileName, PageStackAction.Animated)
            }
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
                objectName: "openDocument"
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
