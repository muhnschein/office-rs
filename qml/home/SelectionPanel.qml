// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

DockedPanel {
    id: panel

    property bool sharing
    readonly property int buttons: sharing ? 3 : 2
    readonly property bool wantsSharing: Recent.shareable

    signal share()
    signal more()

    function refresh() {
        if (Recent.selectedCount > 0)
            sharing = wantsSharing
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
