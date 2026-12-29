// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property QtObject document
    property string alignment
    readonly property var look: document && document.look ? document.look : ({})
    readonly property bool table: look.table === true

    signal asked(string name)
    signal chosen(string name, string value)

    allowedOrientations: Orientation.All

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height + Theme.paddingLarge

        Column {
            id: column

            width: parent.width

            PageHeader {
                title: qsTrId("office-text-more")
            }
            SectionHeader {
                //% "Text"
                text: qsTrId("office-text-more-text")
            }
            SignRow {
                objectName: "highlight"
                sign: "../icons/highlight.svg"
                //% "Highlight"
                text: qsTrId("office-text-highlight")
                value: swatch.length > 0 ? "" : qsTrId("office-text-highlight-none")
                swatch: page.look.highlight || ""
                onClicked: page.asked("highlight")
            }
            SignRow {
                objectName: "clear"
                sign: "../icons/clear.svg"
                //% "Clear formatting"
                text: qsTrId("office-text-clear")
                onClicked: page.chosen("clear", "")
            }
            SectionHeader {
                //% "Paragraph"
                text: qsTrId("office-text-more-paragraph")
            }
            SignRow {
                objectName: "align"
                sign: "../icons/align.svg"
                //% "Alignment"
                text: qsTrId("office-text-align")
                value: page.alignment
                onClicked: page.asked("align")
            }
            SectionHeader {
                visible: page.table
                //% "Table"
                text: qsTrId("office-text-more-table")
            }
            SignRow {
                objectName: "above"
                visible: page.table
                sign: "../icons/row-above.svg"
                //% "Add row above"
                text: qsTrId("office-text-row-above")
                onClicked: page.chosen("row", "above")
            }
            SignRow {
                objectName: "below"
                visible: page.table
                sign: "../icons/row-below.svg"
                //% "Add row below"
                text: qsTrId("office-text-row-below")
                onClicked: page.chosen("row", "below")
            }
            SignRow {
                objectName: "delete"
                visible: page.table
                sign: "../icons/row-delete.svg"
                //% "Delete row"
                text: qsTrId("office-text-row-delete")
                onClicked: page.chosen("row", "delete")
            }
        }

        VerticalScrollDecorator { }
    }
}
