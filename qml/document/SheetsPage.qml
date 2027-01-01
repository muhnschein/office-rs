// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

Page {
    id: page

    property Document document: Document { }
    property int current
    readonly property bool fixed: document.revision > 0 && document.isFixed()

    signal picked(int sheet)
    signal changed(int sheet, string tool, string value)

    function change(sheet, tool) {
        changed(sheet, tool, "")
        pageStack.pop()
    }

    function rename(sheet) {
        var dialog = pageStack.push(Qt.resolvedUrl("SheetNameDialog.qml"), {
            document: document,
            sheet: sheet,
            acceptDestination: pageStack.previousPage(page),
            acceptDestinationAction: PageStackAction.Pop
        })
        dialog.renamed.connect(function(name) { changed(sheet, "rename", name) })
    }

    allowedOrientations: Orientation.All

    SilicaListView {
        objectName: "list"
        anchors.fill: parent
        model: page.document.pageCount

        header: PageHeader {
            //% "Sheets"
            title: qsTrId("office-sheets-title")
        }

        PullDownMenu {
            visible: !page.fixed

            MenuItem {
                objectName: "add"
                //% "New sheet"
                text: qsTrId("office-sheets-new")
                onClicked: page.change(page.current, "add")
            }
        }

        delegate: ListItem {
            id: row

            readonly property int sheet: index

            objectName: "sheet"
            contentHeight: Theme.itemSizeSmall
            menu: page.fixed ? null : changes
            onClicked: {
                page.picked(row.sheet)
                pageStack.pop()
            }

            Label {
                objectName: "name"
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                truncationMode: TruncationMode.Fade
                color: row.highlighted || row.sheet === page.current ? Theme.highlightColor : Theme.primaryColor
                text: page.document.pageName(row.sheet)
            }
            Component {
                id: changes

                ContextMenu {
                    MenuItem {
                        objectName: "rename"
                        //% "Rename"
                        text: qsTrId("office-sheets-rename")
                        onClicked: page.rename(row.sheet)
                    }
                    MenuItem {
                        objectName: "delete"
                        //% "Delete"
                        text: qsTrId("office-sheets-delete")
                        visible: page.document.pageCount > 1
                        onClicked: page.change(row.sheet, "delete")
                    }
                }
            }
        }

        VerticalScrollDecorator {}
    }
}
