// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property bool bold
    property int rows: 1
    property string column
    property string cell
    property bool frozen
    readonly property var sections: [
        {
            //% "Cells"
            title: qsTrId("office-sheet-more-cells"),
            entries: [
                {
                    name: "bold",
                    //% "Bold"
                    text: qsTrId("office-sheet-bold"),
                    //% "On"
                    value: page.bold ? qsTrId("office-sheet-on") : "",
                    sign: "bold"
                },
                {
                    name: "fillDown",
                    //% "Fill down"
                    text: qsTrId("office-sheet-fill-down"),
                    sign: "fill-down"
                },
                {
                    name: "sort",
                    //% "Sort"
                    text: qsTrId("office-sheet-sort"),
                    sign: "sort",
                    choices: [
                        //% "A to Z"
                        { name: "sortUp", text: qsTrId("office-sheet-sort-up") },
                        //% "Z to A"
                        { name: "sortDown", text: qsTrId("office-sheet-sort-down") }
                    ]
                }
            ]
        },
        {
            //% "Rows and columns"
            title: qsTrId("office-sheet-more-lines"),
            entries: [
                {
                    name: "insertRows",
                    //% "Add rows above"
                    text: qsTrId("office-sheet-rows-above"),
                    sign: "row-above"
                },
                {
                    name: "insertRowsBelow",
                    //% "Add rows below"
                    text: qsTrId("office-sheet-rows-below"),
                    sign: "row-below"
                },
                {
                    name: "deleteRows",
                    //% "Delete %n rows"
                    text: qsTrId("office-sheet-delete-rows", page.rows),
                    sign: "row-delete"
                },
                {
                    name: "columnWidth",
                    //% "Column width"
                    text: qsTrId("office-sheet-column-width"),
                    sign: "column-width"
                },
                {
                    name: page.frozen ? "unfreezePanes" : "freezePanes",
                    //% "Unfreeze panes"
                    text: page.frozen ? qsTrId("office-sheet-unfreeze")
                                      //% "Freeze panes"
                                      : qsTrId("office-sheet-freeze"),
                    given: page.cell,
                    sign: page.frozen ? "unfreeze" : "freeze"
                }
            ]
        }
    ]

    signal picked(string name, string value)

    function pick(name, value) {
        picked(name, value)
        pageStack.pop()
    }

    allowedOrientations: Orientation.All

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: list.height + Theme.paddingLarge

        Column {
            id: list

            objectName: "list"
            width: parent.width

            PageHeader {
                //% "More"
                title: qsTrId("office-sheet-more")
            }
            Repeater {
                model: page.sections

                Column {
                    width: list.width

                    SectionHeader {
                        text: modelData.title
                    }
                    Repeater {
                        model: modelData.entries

                        ListItem {
                            id: row

                            readonly property var choices: modelData.choices || []

                            objectName: modelData.name
                            contentHeight: Theme.itemSizeSmall
                            menu: choices.length > 0 ? choosing : null
                            onClicked: {
                                if (choices.length > 0)
                                    openMenu()
                                else
                                    page.pick(modelData.name, modelData.given || "")
                            }

                            Sign {
                                id: icon

                                x: Theme.horizontalPageMargin
                                anchors.verticalCenter: parent.verticalCenter
                                highlighted: row.highlighted
                                source: "../icons/" + modelData.sign + ".svg"
                            }
                            Label {
                                id: name

                                objectName: "name"
                                anchors {
                                    left: icon.right
                                    leftMargin: Theme.paddingLarge
                                    verticalCenter: parent.verticalCenter
                                }
                                width: Math.min(implicitWidth, parent.width - x - value.width - Theme.paddingLarge
                                                               - Theme.horizontalPageMargin)
                                truncationMode: TruncationMode.Fade
                                color: row.highlighted ? Theme.highlightColor : Theme.primaryColor
                                text: modelData.text
                            }
                            Label {
                                id: value

                                objectName: "value"
                                anchors {
                                    left: name.right
                                    leftMargin: Theme.paddingLarge
                                    verticalCenter: parent.verticalCenter
                                }
                                color: Theme.highlightColor
                                text: modelData.value || ""
                            }

                            Component {
                                id: choosing

                                ContextMenu {
                                    Repeater {
                                        model: row.choices

                                        MenuItem {
                                            objectName: modelData.name
                                            text: modelData.text
                                            onClicked: page.pick(modelData.name, page.column)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        VerticalScrollDecorator {}
    }
}
