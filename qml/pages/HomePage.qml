// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import Kirjo 1.0
import "../home"

Page {
    id: homePage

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
        Remorse.popupAction(homePage, qsTrId("office-home-cleared"), function() { Recent.clear() })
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
                homePage.look()
        }
    }

    Timer {
        id: openLater

        interval: 0
        onTriggered: homePage.openPicked()
    }

    Component {
        id: picker

        FilePickerPage {
            nameFilters: App.fileFilters
            onSelectedContentPropertiesChanged: homePage.picked = selectedContentProperties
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
            path: model.path
            fileName: model.fileName
            kind: model.kind
            place: model.place
            presence: model.presence
            page: model.page
            pages: model.pages
            seen: model.seen
            now: list.now
            onClicked: homePage.open(path, fileName)
        }

        PullDownMenu {
            MenuItem {
                //% "About"
                text: qsTrId("office-home-menu-about")
                onClicked: pageStack.push(Qt.resolvedUrl("AboutPage.qml"))
            }
            MenuItem {
                objectName: "clear"
                readonly property bool wanted: list.count > 0

                visible: wanted
                //% "Clear list"
                text: qsTrId("office-home-menu-clear")
                onClicked: homePage.clear()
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
