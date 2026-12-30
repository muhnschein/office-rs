// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property string current

    signal chosen(string size)

    function size(text) {
        var number = /^\d+([.,]\d*)?$/.test(text) ? Number(text.replace(",", ".")) : 0
        return number >= 1 && number <= 1638 && number * 2 % 1 === 0 ? String(number) : ""
    }

    allowedOrientations: Orientation.All

    SilicaListView {
        id: list

        objectName: "choices"
        anchors.fill: parent
        model: ["8", "9", "10", "11", "12", "14", "16", "18", "20", "24", "28", "36", "48", "72"]
        header: Column {
            width: list.width

            PageHeader {
                title: qsTrId("office-text-size")
            }
            TextField {
                id: field

                readonly property string wanted: page.size(text)

                objectName: "anySize"
                width: parent.width
                //% "Any size"
                label: qsTrId("office-text-size-any")
                //% "From 1 to 1638, in halves"
                description: errorHighlight ? qsTrId("office-text-size-limits") : ""
                text: page.current
                errorHighlight: text.length > 0 && wanted.length === 0
                inputMethodHints: Qt.ImhFormattedNumbersOnly
                EnterKey.enabled: wanted.length > 0
                EnterKey.iconSource: "image://theme/icon-m-enter-accept"
                EnterKey.onClicked: page.chosen(wanted)
            }
        }
        delegate: ChoiceRow {
            height: Theme.itemSizeExtraSmall
            name: modelData
            current: name === page.current
            onClicked: page.chosen(modelData)
        }

        VerticalScrollDecorator { }
    }
}
