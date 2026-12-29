// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import OfficeRs 1.0

Page {
    id: page

    property var picked
    property Item document
    property bool discarding

    function settle() {
        if (status !== PageStatus.Active)
            return
        if (document && document.unsaved && !discarding)
            ask()
        else if (document)
            closeDocument()
        if (!document && picked)
            openPicked()
    }

    function openPicked() {
        var file = picked
        picked = undefined
        var made = Qt.createComponent(Qt.resolvedUrl("DocumentPage.qml"))
        document = made.createObject(page, { path: file.filePath, fileName: file.fileName })
        pageStack.push(document)
    }

    function closeDocument() {
        var closed = document
        document = null
        discarding = false
        closed.destroy()
    }

    function ask() {
        var question = pageStack.push([document, {
            page: Qt.resolvedUrl("QuestionDialog.qml"),
            properties: {
                //% "Save changes?"
                title: qsTrId("office-leave-title"),
                //% "%1 has changes that are not saved yet."
                text: qsTrId("office-leave-text").arg(document.fileName),
                //% "Save"
                acceptText: qsTrId("office-leave-save"),
                cancelText: qsTrId("office-replace-cancel"),
                //% "Discard changes"
                otherText: qsTrId("office-leave-discard")
            }
        }])
        question.accepted.connect(document.saveAndLeave)
        question.otherChosen.connect(discard)
    }

    function discard() {
        discarding = !!pageStack.pop(page)
    }

    allowedOrientations: Orientation.All
    onStatusChanged: later.restart()

    Timer {
        id: later

        interval: 0
        onTriggered: page.settle()
    }

    Component {
        id: picker

        FilePickerPage {
            nameFilters: App.fileFilters
            onSelectedContentPropertiesChanged: page.picked = selectedContentProperties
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
