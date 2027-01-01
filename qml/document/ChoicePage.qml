// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property string title
    property string current
    property var choices: []
    readonly property real usualSize: choices.length > 0 && choices[0].look ? choices[0].look.size : 0

    signal chosen(string id)

    function fontSize(look) {
        var size = Theme.fontSizeMedium * (look.size > 0 && usualSize > 0 ? look.size / usualSize : 1)
        return Math.round(Math.max(Theme.fontSizeSmall, Math.min(Theme.fontSizeExtraLarge, size)))
    }

    allowedOrientations: Orientation.All

    SilicaListView {
        objectName: "choices"
        anchors.fill: parent
        model: page.choices
        header: PageHeader {
            title: page.title
        }
        delegate: ChoiceRow {
            readonly property var look: modelData.look || ({})

            name: modelData.name
            number: modelData.number || ""
            font {
                family: look.font || Theme.fontFamily
                pixelSize: page.fontSize(look)
                bold: look.bold === true
                italic: look.italic === true
            }
            current: (modelData.number ? modelData.id : name) === page.current
            onClicked: page.chosen(modelData.id)
        }

        VerticalScrollDecorator { }
    }
}
