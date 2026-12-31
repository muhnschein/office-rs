// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Share 1.0
import Alcedo 1.0

ApplicationWindow {
    id: window

    property string waiting
    property Item saving

    function openFile(url) {
        waiting = App.localPath(url) || waiting
        openWaiting()
        activate()
    }

    function openWaiting() {
        if (saving && saving.failed)
            waiting = ""
        if (!waiting || pageStack.busy)
            return
        saving = pageStack.find(function(page) { return page.saving === true }) || null
        if (saving) {
            if (pageStack.currentPage !== saving)
                pageStack.pop(saving, PageStackAction.Immediate)
            return
        }
        var home = pageStack.find(function(page) { return page.openOnceActive !== undefined })
        var path = waiting
        waiting = ""
        if (pageStack.find(function(page) { return page.path === path && !page.failed && !page.replaced() }))
            return
        if (pageStack.currentPage !== home)
            pageStack.pop(home, PageStackAction.Immediate)
        home.openOnceActive(path, path.split("/").pop(), PageStackAction.Immediate)
    }

    initialPage: Qt.resolvedUrl("pages/HomePage.qml")
    cover: Qt.resolvedUrl("cover/CoverPage.qml")
    allowedOrientations: defaultAllowedOrientations

    Component.onCompleted: service.active = true

    ShareProvider {
        method: "files"
        onTriggered: window.openFile(resources[0].filePath)
    }

    Loader {
        id: service

        active: false
        sourceComponent: AppService {
            onActivated: window.activate()
            onOpened: window.openFile(url)
        }
    }

    Connections {
        target: pageStack
        onBusyChanged: onceSettled.restart()
    }

    Connections {
        target: window.saving
        onSavingChanged: onceSettled.restart()
    }

    Timer {
        id: onceSettled

        interval: 0
        onTriggered: window.openWaiting()
    }
}
