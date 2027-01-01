// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property QtObject document
    property var alignments: []
    readonly property var look: document && document.look ? document.look : ({})
    readonly property bool words: !!document && document.selecting === true
    readonly property bool table: look.table === true

    signal asked(string name)
    signal chosen(string name, string value)
    signal searched()
    signal shared()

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
            SignRow {
                objectName: "searchHeld"
                visible: page.words
                sign: "image://theme/icon-m-search"
                text: qsTrId("office-document-search")
                onClicked: page.searched()
            }
            SignRow {
                objectName: "shareHeld"
                visible: page.words
                sign: "image://theme/icon-m-share"
                text: qsTrId("office-text-share")
                onClicked: page.shared()
            }
            SectionHeader {
                //% "Paragraph"
                text: qsTrId("office-text-more-paragraph")
            }
            ComboBox {
                id: align

                objectName: "align"
                leftMargin: sign.x + sign.width + Theme.paddingLarge
                //% "Alignment"
                label: qsTrId("office-text-align")
                currentIndex: page.alignments.map(function(one) { return one.id }).indexOf(page.look.align)
                menu: ContextMenu {
                    Repeater {
                        model: page.alignments

                        MenuItem {
                            text: modelData.name
                            onClicked: page.chosen("align", modelData.id)
                        }
                    }
                }

                Sign {
                    id: sign

                    x: Theme.horizontalPageMargin
                    y: (Theme.itemSizeSmall - height) / 2
                    highlighted: align.highlighted
                    source: "../icons/align.svg"
                }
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
