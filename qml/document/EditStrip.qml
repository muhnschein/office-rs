// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Row {
    id: strip

    property QtObject document
    property bool writing
    property bool blocked
    property bool pending
    property var ready: function() { return true }
    readonly property bool shown: writing || !!document && (document.canUndo || document.canRedo)

    signal used(int step)

    function use(redo) {
        Qt.inputMethod.commit()
        if (ready())
            used(redo ? document.redo() : document.undo())
    }

    visible: shown

    Repeater {
        model: [
            //% "Undo"
            qsTrId("office-edit-undo"),
            //% "Redo"
            qsTrId("office-edit-redo")
        ]

        BackgroundItem {
            id: button

            objectName: ["undo", "redo"][index]
            width: name.width + 2 * Theme.paddingMedium
            height: Theme.itemSizeExtraSmall
            enabled: !strip.blocked && !!strip.document && (index === 0 ? strip.document.canUndo : strip.document.canRedo && !strip.pending)
            opacity: enabled ? 1 : Theme.opacityLow
            onClicked: strip.use(index === 1)

            Label {
                id: name

                objectName: "name"
                anchors.centerIn: parent
                opacity: button.enabled ? 1 : Theme.opacityLow
                text: modelData
            }
        }
    }
}
