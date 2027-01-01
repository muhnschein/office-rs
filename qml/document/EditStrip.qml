// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Row {
    id: strip

    property QtObject document
    property bool blocked
    property bool pending
    property var ready: function() { return true }
    readonly property bool undoes: !!document && document.canUndo
    readonly property bool redoes: !!document && document.canRedo
    readonly property bool shown: undoes || redoes

    signal used(int step)

    function use(redo) {
        Qt.inputMethod.commit()
        if (ready())
            used(redo ? document.redo() : document.undo())
    }

    visible: shown

    SignButton {
        objectName: "undo"
        width: Theme.itemSizeExtraSmall
        height: Theme.itemSizeExtraSmall
        opacity: strip.undoes ? 1 : 0
        enabled: strip.undoes && !strip.blocked
        sign: "../icons/undo.svg"
        //% "Undo"
        name: qsTrId("office-edit-undo")
        onClicked: strip.use(false)
    }
    SignButton {
        objectName: "redo"
        width: Theme.itemSizeExtraSmall
        height: Theme.itemSizeExtraSmall
        visible: strip.redoes
        enabled: strip.redoes && !strip.blocked && !strip.pending
        sign: "../icons/redo.svg"
        //% "Redo"
        name: qsTrId("office-edit-redo")
        onClicked: strip.use(true)
    }
}
