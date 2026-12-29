// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import Kirjo 1.0
import "../home"

Page {
    id: page

    property var picked

    function openPicked() {
        if (status !== PageStatus.Active || !picked)
            return
        var file = picked
        picked = undefined
        open(file.filePath, file.fileName)
    }

    function look() {
        if (status !== PageStatus.Active)
            return
        list.now = new Date()
        Recent.check()
    }

    function open(path, fileName) {
        pageStack.push(Qt.resolvedUrl("DocumentPage.qml"), { path: path, fileName: fileName })
    }

    function clear() {
        //% "Cleared the list"
        Remorse.popupAction(page, qsTrId("office-home-cleared"), function() { Recent.clear() })
    }

    allowedOrientations: Orientation.All
    onStatusChanged: {
        openLater.restart()
        look()
    }

    Connections {
        target: Qt.application
        onActiveChanged: {
            if (Qt.application.active)
                page.look()
        }
    }

    Timer {
        id: openLater

        interval: 0
        onTriggered: page.openPicked()
    }

    Component {
        id: picker

        FilePickerPage {
            nameFilters: App.fileFilters
            onSelectedContentPropertiesChanged: page.picked = selectedContentProperties
        }
    }

    SilicaListView {
        id: list

        property date now: new Date()

        objectName: "recent"
        anchors.fill: parent
        model: Recent
        header: PageHeader {
            //% "Recent"
            title: qsTrId("office-home-title")
        }
        delegate: RecentFile {
            onClicked: page.open(path, fileName)
        }

        PullDownMenu {
            MenuItem {
                //% "About"
                text: qsTrId("office-home-menu-about")
                onClicked: pageStack.push(Qt.resolvedUrl("AboutPage.qml"))
            }
            MenuItem {
                objectName: "clear"
                visible: list.count > 0
                //% "Clear list"
                text: qsTrId("office-home-menu-clear")
                onClicked: page.clear()
            }
            MenuItem {
                objectName: "openDocument"
                //% "Open file"
                text: qsTrId("office-home-menu-open")
                onClicked: pageStack.push(picker)
            }
        }

        ViewPlaceholder {
            objectName: "empty"
            enabled: list.count === 0
            //% "No files opened yet"
            text: qsTrId("office-home-empty")
            //% "Pull down to open one"
            hintText: qsTrId("office-home-empty-hint")
        }

        VerticalScrollDecorator { }
    }
}
