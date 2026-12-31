// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property var functions: []
    property string wanted

    signal picked(string name)

    function found() {
        return functions.filter(function(entry) { return entry.name.toLowerCase().indexOf(wanted) >= 0 })
    }

    allowedOrientations: Orientation.All

    SilicaListView {
        objectName: "list"
        anchors.fill: parent
        currentIndex: -1
        model: page.found()

        header: Column {
            width: parent.width

            PageHeader {
                //% "Functions"
                title: qsTrId("office-functions-title")
            }
            SearchField {
                objectName: "search"
                width: parent.width
                inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                EnterKey.iconSource: "image://theme/icon-m-enter-close"
                EnterKey.onClicked: focus = false
                onTextChanged: page.wanted = text.trim().toLowerCase()
            }
        }

        delegate: ListItem {
            objectName: "entry"
            contentHeight: Theme.itemSizeMedium
            onClicked: {
                page.picked(modelData.name)
                pageStack.pop()
            }

            Column {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                anchors.verticalCenter: parent.verticalCenter

                Label {
                    width: parent.width
                    truncationMode: TruncationMode.Fade
                    color: highlighted ? Theme.highlightColor : Theme.primaryColor
                    text: modelData.name
                }
                Label {
                    width: parent.width
                    truncationMode: TruncationMode.Fade
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
                    text: modelData.signature
                }
            }
        }

        ViewPlaceholder {
            enabled: page.wanted.length > 0 && page.found().length === 0
            //% "No functions found"
            text: qsTrId("office-functions-none")
        }

        VerticalScrollDecorator {}
    }
}
