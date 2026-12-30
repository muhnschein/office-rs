// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

PullDownMenu {
    id: menu

    property Document document: Document { }

    busy: document.saving || document.checking

    MenuItem {
        objectName: "share"
        text: qsTrId("office-select-share")
        enabled: !menu.document.saving
        onClicked: pageStack.currentPage.share()
    }
    MenuItem {
        objectName: "saveCopy"
        text: qsTrId("office-copy-accept")
        enabled: !menu.document.saving
        onClicked: pageStack.currentPage.saveCopy()
    }
    MenuItem {
        objectName: "save"
        //% "Save"
        text: qsTrId("office-document-save")
        enabled: menu.document.unsaved && !menu.document.saving
        onClicked: menu.document.save()
    }
}
