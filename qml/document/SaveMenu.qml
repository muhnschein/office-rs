// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0

PullDownMenu {
    id: menu

    property Document document: Document { }

    busy: document.saving

    MenuItem {
        objectName: "save"
        //% "Save"
        text: qsTrId("office-document-save")
        enabled: menu.document.unsaved && !menu.document.saving
        onClicked: menu.document.save()
    }
}
