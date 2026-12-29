// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property string current

    signal chosen(string color)

    function choose(color) {
        chosen(color)
        pageStack.pop()
    }

    allowedOrientations: Orientation.All

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column

            width: parent.width

            PageHeader {
                //% "Text color"
                title: qsTrId("office-text-color")
            }
            BackgroundItem {
                objectName: "automatic"
                highlighted: down || page.current.length === 0
                onClicked: page.choose("")

                Label {
                    x: Theme.horizontalPageMargin
                    anchors.verticalCenter: parent.verticalCenter
                    color: parent.highlighted ? Theme.highlightColor : Theme.primaryColor
                    //% "Automatic"
                    text: qsTrId("office-text-color-automatic")
                }
            }
            ColorPicker {
                objectName: "colors"
                isPortrait: page.isPortrait
                columns: page.isPortrait ? 3 : 6
                onColorClicked: page.choose(String(color))
                Component.onCompleted: colors = ["#000000", "#666666", "#ffffff"].concat(colors)
            }
        }

        VerticalScrollDecorator { }
    }
}
