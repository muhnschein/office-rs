// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

DockedPanel {
    id: panel

    property bool sharing
    property bool acting: true
    readonly property int buttons: 1 + (sharing ? 1 : 0) + (acting ? 1 : 0)
    readonly property bool wantsActing: Recent.selectedUnsaved === 0 || Recent.selectedUnsaved === Recent.selectedCount
    readonly property bool wantsSharing: Recent.shareable

    signal share()
    signal more()

    function refresh() {
        if (Recent.selectedCount === 0)
            return
        sharing = wantsSharing
        acting = wantsActing
    }

    dock: Dock.Bottom
    width: parent ? parent.width : 0
    height: Theme.itemSizeLarge
    onOpenChanged: {
        refresh()
        if (!open && Recent.selectedCount > 0)
            Recent.unselect()
    }
    onWantsSharingChanged: refresh()
    onWantsActingChanged: refresh()
    background: BarBackground { }

    Binding {
        target: panel
        property: "open"
        value: Recent.selectedCount > 0
    }
    Row {
        width: panel.width
        height: panel.height

        DockButton {
            objectName: "share"
            visible: panel.sharing
            width: panel.width / panel.buttons
            sign: "image://theme/icon-m-share"
            //% "Share"
            description: qsTrId("office-select-share")
            onClicked: panel.share()
        }
        DockButton {
            objectName: "more"
            visible: panel.acting
            width: panel.width / panel.buttons
            sign: "more"
            //% "More actions"
            description: qsTrId("office-select-more")
            onClicked: panel.more()
        }
        DockButton {
            objectName: "stop"
            width: panel.width / panel.buttons
            sign: "image://theme/icon-m-dismiss"
            key: true
            //% "Stop selecting"
            description: qsTrId("office-select-stop")
            onClicked: Recent.unselect()
        }
    }
}
