// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

PullDownMenu {
    id: menu

    property Item owner
    readonly property bool selecting: Recent.selectedCount > 0

    MenuItem {
        visible: menu.selecting
        //% "Select all"
        text: qsTrId("office-home-menu-select-all")
        onClicked: Recent.selectAll()
    }
    MenuItem {
        visible: menu.selecting
        //% "Clear selection"
        text: qsTrId("office-home-menu-unselect")
        onClicked: Recent.unselect()
    }
    MenuItem {
        visible: !menu.selecting
        //% "About"
        text: qsTrId("office-home-menu-about")
        onClicked: pageStack.push(Qt.resolvedUrl("../pages/AboutPage.qml"))
    }
    MenuItem {
        objectName: "clear"
        readonly property int unsaved: Recent.unsaved.length + (Recent.latest.unsaved ? 1 : 0)
        readonly property bool wanted: !menu.selecting && Recent.count > unsaved

        visible: wanted
        //% "Clear list"
        text: qsTrId("office-home-menu-clear")
        onClicked: menu.owner.clear()
    }
    MenuItem {
        objectName: "newFile"
        visible: !menu.selecting
        //% "New file"
        text: qsTrId("office-home-menu-new")
        onClicked: menu.owner.askForNew()
    }
    MenuItem {
        objectName: "openDocument"
        visible: !menu.selecting
        //% "Open file"
        text: qsTrId("office-home-menu-open")
        onClicked: menu.owner.pick()
    }
}
