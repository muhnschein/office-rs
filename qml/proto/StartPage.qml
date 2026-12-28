// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    allowedOrientations: Orientation.Portrait

    Column {
        width: parent.width

        PageHeader { title: "Opening page trial" }
        Repeater {
            model: [
                { text: "Text page", file: "DocPage.qml", timed: false },
                { text: "Text page, timed run", file: "DocPage.qml", timed: true },
                { text: "Sheet", file: "SheetPage.qml", timed: false },
                { text: "Sheet, timed run", file: "SheetPage.qml", timed: true }
            ]

            ListItem {
                contentHeight: Theme.itemSizeMedium
                onClicked: pageStack.push(Qt.resolvedUrl(modelData.file), { timed: modelData.timed })

                Label {
                    x: Theme.horizontalPageMargin
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.text
                }
            }
        }
    }
}
