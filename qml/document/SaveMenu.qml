// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

PullDownMenu {
    id: menu

    property Document document: Document { }
    property bool pending
    property var ready: function() { return true }
    property alias other: other.text
    property alias otherEnabled: other.enabled

    signal otherChosen()
    signal search()

    busy: document.saving || document.checking

    MenuItem {
        id: other

        objectName: "other"
        visible: text !== ""
        onClicked: menu.otherChosen()
    }
    MenuItem {
        objectName: "share"
        text: qsTrId("office-select-share")
        enabled: !menu.document.saving
        onClicked: if (menu.ready()) pageStack.currentPage.share()
    }
    MenuItem {
        objectName: "saveCopy"
        text: qsTrId("office-copy-accept")
        enabled: !menu.document.saving
        onClicked: if (menu.ready()) pageStack.currentPage.saveCopy()
    }
    MenuItem {
        objectName: "save"
        //% "Save"
        text: qsTrId("office-document-save")
        enabled: (menu.document.unsaved || menu.pending) && !menu.document.saving
        onClicked: if (menu.ready()) menu.document.save()
    }
    MenuItem {
        objectName: "search"
        //% "Search"
        text: qsTrId("office-document-search")
        onClicked: menu.search()
    }
}
