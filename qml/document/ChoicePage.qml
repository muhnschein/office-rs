// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property string title
    property string current
    property var choices: []

    signal chosen(string id)

    allowedOrientations: Orientation.All

    SilicaListView {
        objectName: "choices"
        anchors.fill: parent
        model: page.choices
        header: PageHeader {
            title: page.title
        }
        delegate: BackgroundItem {
            highlighted: down || modelData.name === page.current
            onClicked: {
                page.chosen(modelData.id)
                pageStack.pop()
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                anchors.verticalCenter: parent.verticalCenter
                color: parent.highlighted ? Theme.highlightColor : Theme.primaryColor
                textFormat: Text.PlainText
                truncationMode: TruncationMode.Fade
                text: modelData.name
            }
        }

        VerticalScrollDecorator { }
    }
}
