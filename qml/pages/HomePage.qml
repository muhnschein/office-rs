// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import Sailfish.Share 1.0
import Kirjo 1.0
import "../home"

Page {
    id: homePage

    property var waiting
    property date now: new Date()
    readonly property bool selecting: Recent.selectedCount > 0
    //% "%n selected"
    readonly property string title: selecting ? qsTrId("office-home-selected", Recent.selectedCount)
                                              : qsTrId("office-app-name")

    function onceActive(work) {
        waiting = work
        workLater.restart()
    }

    function work() {
        if (status !== PageStatus.Active || !waiting)
            return
        var next = waiting
        waiting = undefined
        next()
    }

    function look() {
        if (status !== PageStatus.Active)
            return
        now = new Date()
        Recent.check()
    }

    function open(path, fileName) {
        pageStack.push(Qt.resolvedUrl("DocumentPage.qml"), { path: path, fileName: fileName })
    }

    function openOnceActive(path, fileName) {
        onceActive(function() { homePage.open(path, fileName) })
    }

    function choose(path, fileName) {
        if (selecting)
            Recent.toggle(path)
        else
            open(path, fileName)
    }

    function pick() {
        pageStack.push(picker)
    }

    function clear() {
        //% "Cleared the list"
        Remorse.popupAction(homePage, qsTrId("office-home-cleared"), function() { Recent.clear() })
    }

    function share() {
        shareAction.resources = Recent.selectedPaths().map(function(path) {
            return "file://" + path.split("/").map(encodeURIComponent).join("/")
        })
        Recent.unselect()
        shareAction.trigger()
    }

    function showMore() {
        var paths = Recent.selectedPaths()
        var name = paths.length === 1 ? paths[0].split("/").pop() : title
        var page = pageStack.push(Qt.resolvedUrl("SelectionPage.qml"), { title: name })
        page.removal.connect(function() { homePage.remove(paths) })
    }

    function remove(paths) {
        Recent.unselect()
        onceActive(function() {
            //% "Removed %n files from the list"
            var text = qsTrId("office-recent-forgotten", paths.length)
            Remorse.popupAction(homePage, text, function() { Recent.forget(paths) })
        })
    }

    allowedOrientations: Orientation.All
    onStatusChanged: {
        workLater.restart()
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
        id: workLater

        interval: 0
        onTriggered: homePage.work()
    }

    ShareAction {
        id: shareAction

        mimeType: "application/*"
    }

    Component {
        id: picker

        FilePickerPage {
            nameFilters: App.fileFilters
            onSelectedContentPropertiesChanged: {
                var file = selectedContentProperties
                homePage.openOnceActive(file.filePath, file.fileName)
            }
        }
    }

    Component {
        id: upright

        FileGrid {
            id: grid

            x: -gap
            width: homePage.width + 2 * gap
            height: homePage.height
            latest: headerItem ? headerItem.latest : null
            drag: dragSelect
            now: homePage.now
            room: panel.visibleSize
            onChosen: homePage.choose(path, fileName)
            header: Column {
                property alias latest: latestFile

                x: grid.gap
                width: homePage.width

                PageHeader {
                    objectName: "title"
                    page: homePage
                    title: homePage.title
                }
                LatestFile {
                    id: latestFile

                    width: parent.width
                    height: implicitHeight
                    drag: dragSelect
                    now: homePage.now
                    onChosen: homePage.choose(path, fileName)
                }
                SectionHeader {
                    visible: grid.count > 0
                    //% "Recent"
                    text: qsTrId("office-home-recent")
                }
            }

            HomeMenu {
                owner: homePage
            }
            EmptyHint { }
        }
    }

    Component {
        id: turned

        SilicaFlickable {
            readonly property alias view: grid

            anchors {
                fill: parent
                bottomMargin: panel.visibleSize
            }
            contentHeight: height

            HomeMenu {
                owner: homePage
            }
            PageHeader {
                id: header

                objectName: "title"
                page: homePage
                title: homePage.title
            }
            LatestFile {
                id: latestFile

                anchors.top: header.bottom
                width: Math.floor(parent.width / 2)
                height: parent.height - header.height
                drag: dragSelect
                now: homePage.now
                onChosen: homePage.choose(path, fileName)
            }
            FileGrid {
                id: grid

                anchors.top: header.bottom
                x: latestFile.width
                width: parent.width - x + gap
                height: latestFile.height
                clip: true
                latest: latestFile
                drag: dragSelect
                now: homePage.now
                onChosen: homePage.choose(path, fileName)
                header: SectionHeader {
                    visible: grid.count > 0
                    text: qsTrId("office-home-recent")
                }
            }
            EmptyHint { }
        }
    }

    Loader {
        id: layout

        readonly property Item view: item ? item.view || item : null

        objectName: "layout"
        anchors.fill: parent
        sourceComponent: homePage.isPortrait ? upright : turned
    }

    DragSelect {
        id: dragSelect

        objectName: "drag"
        view: layout.view
        bottomInset: homePage.isPortrait ? panel.visibleSize : 0
    }

    SelectionPanel {
        id: panel

        onShare: homePage.share()
        onMore: homePage.showMore()
    }
}
