// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property string current

    signal chosen(string font)

    function fill(here) {
        var others = ["Arial", "Calibri", "Cambria", "Courier New", "Times New Roman"].concat(here)
        others = others.filter(function(name, place) { return name !== page.current && others.indexOf(name) === place })
        others.sort(function(one, other) { return one.localeCompare(other) })
        if (current.length > 0)
            others.unshift(current)
        fonts.clear()
        others.forEach(function(name) {
            fonts.append({ name: name, place: name === page.current ? "document" : "others", missing: here.indexOf(name) < 0 })
        })
    }

    allowedOrientations: Orientation.All
    Component.onCompleted: fill(Qt.fontFamilies())

    ListModel {
        id: fonts
    }

    SilicaListView {
        objectName: "choices"
        anchors.fill: parent
        model: fonts
        header: PageHeader {
            title: qsTrId("office-text-font")
        }
        section {
            property: "place"
            delegate: SectionHeader {
                text: section === "document"
                      //% "In this document"
                      ? qsTrId("office-text-font-document")
                      //% "Other fonts"
                      : qsTrId("office-text-font-others")
            }
        }
        delegate: ChoiceRow {
            name: model.name
            font.family: model.name
            //% "Not on this phone, shown in another font"
            note: model.missing ? qsTrId("office-text-font-missing") : ""
            current: name === page.current
            onClicked: page.chosen(name)
        }

        VerticalScrollDecorator { }
    }
}
