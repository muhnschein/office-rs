// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: strip

    property QtObject document
    property bool writing
    readonly property bool shown: writing || !!document && (document.canUndo || document.canRedo)

    signal used()

    function use(redo) {
        Qt.inputMethod.commit()
        if (redo)
            document.redo()
        else
            document.undo()
        used()
    }

    width: parent ? parent.width : 0
    height: shown ? (width > Screen.width ? 0 : Screen.topCutout.height) + Theme.itemSizeExtraSmall : 0
    visible: shown

    Row {
        anchors {
            right: parent.right
            rightMargin: Theme.horizontalPageMargin - Theme.paddingLarge
            bottom: parent.bottom
        }

        Repeater {
            model: [
                //% "Undo"
                qsTrId("office-edit-undo"),
                //% "Redo"
                qsTrId("office-edit-redo")
            ]

            BackgroundItem {
                objectName: ["undo", "redo"][index]
                width: name.width + 2 * Theme.paddingLarge
                height: Theme.itemSizeExtraSmall
                enabled: !!strip.document && (index === 0 ? strip.document.canUndo : strip.document.canRedo)
                onClicked: strip.use(index === 1)

                Label {
                    id: name

                    anchors.centerIn: parent
                    opacity: parent.enabled ? 1 : Theme.opacityLow
                    text: modelData
                }
            }
        }
    }
}
