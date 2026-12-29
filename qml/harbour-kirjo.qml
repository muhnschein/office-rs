// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

ApplicationWindow {
    id: window

    property string waiting

    function openFile(url) {
        activate()
        waiting = App.localPath(url)
        openWaiting()
    }

    function openWaiting() {
        if (!waiting || pageStack.busy)
            return
        var home = pageStack.find(function(page) { return page.openOnceActive !== undefined })
        if (!home)
            return
        var path = waiting
        waiting = ""
        if (pageStack.find(function(page) { return page.path === path && !page.failed }))
            return
        home.openOnceActive(path, path.split("/").pop(), PageStackAction.Immediate)
        if (pageStack.currentPage !== home)
            pageStack.pop(home, PageStackAction.Immediate)
    }

    initialPage: Qt.resolvedUrl("pages/HomePage.qml")
    cover: Qt.resolvedUrl("cover/CoverPage.qml")
    allowedOrientations: defaultAllowedOrientations

    AppService {
        onActivated: window.activate()
        onOpened: window.openFile(url)
    }

    Connections {
        target: pageStack
        onBusyChanged: window.openWaiting()
        onCurrentPageChanged: window.openWaiting()
    }
}
