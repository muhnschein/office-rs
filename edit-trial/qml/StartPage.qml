// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    function show(file, immediately) {
        pageStack.push(Qt.resolvedUrl(/xlsx$/.test(file) ? "SheetPage.qml" : "TextPage.qml"), { file: file }, immediately ? PageStackAction.Immediate : PageStackAction.Animated)
    }

    onStatusChanged: {
        if (status === PageStatus.Active && startWith.length > 0 && !opened) {
            opened = true
            show(startWith, true)
        }
    }

    property bool opened

    SilicaListView {
        anchors.fill: parent
        header: PageHeader { title: "Editing trial" }
        model: ["jetty.docx", "budget.xlsx", "report-long.docx"]
        delegate: ListItem {
            onClicked: page.show(modelData, false)

            Label {
                x: Theme.horizontalPageMargin
                anchors.verticalCenter: parent.verticalCenter
                text: modelData
            }
        }
    }
}
