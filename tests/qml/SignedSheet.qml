// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/pages"
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int stage
    property var stages: []
    property int finished
    readonly property string signed: Qt.resolvedUrl("../documents/signed.xlsx").toString().replace("file://", "")
    readonly property Item current: pageStack.currentPage
    readonly property bool settled: !!current && !pageStack.busy && current.status === PageStatus.Active
    property Item home

    function sheet() {
        var body = current.ready ? Find.named(current, "body").item : null
        return body && body.document && !body.document.working ? body : null
    }

    function settle(told, lost) {
        var saving = Find.named(current, "saving")
        saving.told = told
        saving.outcome = { problem: "", lost: lost }
        saving.settle()
    }

    function countFinished() {
        Find.named(current, "saving").finished.connect(function() { ++window.finished })
    }

    function rent(body) {
        return body.document.place(0, 0, 0, 150, 45).input
    }

    function openSigned() {
        home = home || current
        if (current !== home)
            return false
        Find.same(home.document, null, "document left behind on the first page")
        home.openOnceActive(signed, "signed.xlsx")
        return true
    }

    function leaveWithoutDraft(body) {
        var file = body.document
        file.savingChanged.connect(function() {
            if (!file.drafting && file.drafted)
                file.drafted = false
        })
        pageStack.navigateBack()
    }

    function change(input) {
        var body = sheet()
        body.document.changeCell(0, "B3", input)
    }

    function backHome() {
        return current === home && !home.document
    }

    initialPage: Component { HomePage { } }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (window.settled && window.stages[window.stage]())
                ++window.stage
        }
    }
}
