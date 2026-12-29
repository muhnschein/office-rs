// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property string current
    property string title
    property string none
    property var colors: []

    signal chosen(string color)

    allowedOrientations: Orientation.All

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column

            width: parent.width

            PageHeader {
                title: page.title
            }
            ChoiceRow {
                objectName: "none"
                name: page.none
                current: page.current.length === 0
                onClicked: page.chosen("")
            }
            ColorPicker {
                objectName: "colors"
                isPortrait: page.isPortrait
                columns: page.isPortrait ? 3 : Math.ceil(colors.length / 3)
                onColorClicked: page.chosen(String(color))
                Component.onCompleted: colors = page.colors.length > 0 ? page.colors : ["#000000", "#666666", "#ffffff"].concat(colors)
            }
        }

        VerticalScrollDecorator { }
    }
}
