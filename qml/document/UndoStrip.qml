// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: strip

    property bool canUndo
    property bool canRedo
    property bool working
    property bool late

    signal undo
    signal redo

    width: parent ? parent.width : 0
    height: Theme.itemSizeSmall
    onWorkingChanged: late = false

    Timer {
        interval: 600
        running: strip.working
        onTriggered: strip.late = true
    }
    BusyIndicator {
        objectName: "busy"
        x: Theme.horizontalPageMargin
        anchors.verticalCenter: parent.verticalCenter
        size: BusyIndicatorSize.Small
        running: strip.late
    }
    Row {
        anchors.right: parent.right

        BackgroundItem {
            objectName: "undo"
            width: undoText.implicitWidth + 2 * Theme.paddingLarge
            height: strip.height
            enabled: strip.canUndo
            opacity: enabled ? 1 : Theme.opacityLow
            onClicked: strip.undo()

            Label {
                id: undoText

                anchors.centerIn: parent
                //% "Undo"
                text: qsTrId("office-sheet-undo")
            }
        }
        BackgroundItem {
            objectName: "redo"
            width: redoText.x + redoText.implicitWidth + Theme.horizontalPageMargin
            height: strip.height
            enabled: strip.canRedo
            opacity: enabled ? 1 : Theme.opacityLow
            onClicked: strip.redo()

            Label {
                id: redoText

                x: Theme.paddingLarge
                anchors.verticalCenter: parent.verticalCenter
                //% "Redo"
                text: qsTrId("office-sheet-redo")
            }
        }
    }
}
