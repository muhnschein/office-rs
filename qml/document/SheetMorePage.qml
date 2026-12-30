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
                    path: "M8 5h5a3.5 3.5 0 0 1 0 7H8zM8 12h6a3.5 3.5 0 0 1 0 7H8z"
                },
                {
                    name: "fillDown",
                    //% "Fill down"
                    text: qsTrId("office-sheet-fill-down"),
                    path: "M5 9l7 7 7-7"
                },
                {
                    name: "sort",
                    //% "Sort"
                    text: qsTrId("office-sheet-sort"),
                    path: "M7 5v14M4 16l3 3 3-3M13 6h7M13 11h5M13 16h3",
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
                    path: "M4 12h16v8H4zM10 12v8M12 9V3M9 6h6"
                },
                {
                    name: "insertRowsBelow",
                    //% "Add rows below"
                    text: qsTrId("office-sheet-rows-below"),
                    path: "M4 4h16v8H4zM10 4v8M12 21v-6M9 18h6"
                },
                {
                    name: "deleteRows",
                    //% "Delete %n rows"
                    text: qsTrId("office-sheet-delete-rows", page.rows),
                    path: "M4 8h16v8H4zM10 8v8M9 19l6 4M15 19l-6 4"
                },
                {
                    name: "columnWidth",
                    //% "Column width"
                    text: qsTrId("office-sheet-column-width"),
                    path: "M4 4v16M20 4v16M7 12h10M9.5 9.5L7 12l2.5 2.5M14.5 9.5L17 12l-2.5 2.5"
                },
                {
                    name: page.frozen ? "unfreezePanes" : "freezePanes",
                    //% "Unfreeze panes"
                    text: page.frozen ? qsTrId("office-sheet-unfreeze")
                                      //% "Freeze panes"
                                      : qsTrId("office-sheet-freeze"),
                    given: page.cell,
                    path: "M4 4h16v16H4zM4 9h16M9 4v16M13 13l3 3M16 13l-3 3"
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

                            StrokeIcon {
                                id: icon

                                x: Theme.horizontalPageMargin
                                anchors.verticalCenter: parent.verticalCenter
                                color: name.color
                                path: modelData.path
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
