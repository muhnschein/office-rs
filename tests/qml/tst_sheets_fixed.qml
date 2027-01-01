// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property int picked: -1
    property int gone
    readonly property var pageStack: ({ pop: function() { root.gone += 1 } })

    SheetsPage {
        id: list

        width: 540
        height: 960
        visible: true
        document: Document {
            path: Qt.resolvedUrl("../documents/budget.ods").toString().replace("file://", "")
            layoutWidth: 400
        }
        onPicked: root.picked = sheet
    }
    Timer {
        interval: 10
        repeat: true
        running: !root.reachedEnd
        onTriggered: {
            if (list.document.revision === 0)
                return
            var view = Find.named(list, "list")
            view.forceLayout()
            view.currentIndex = 1
            var row = view.currentItem
            Find.same(Find.named(row, "name").text, list.document.pageName(1), "name of a sheet that can only be read")
            Find.same(!row.menu, true, "no menu to rename or delete a sheet that can only be read")
            Find.same(view.pullDownMenu.visible, false, "no way to add a sheet to a file that can only be read")
            row.clicked(null)
            Find.same(root.picked + " " + root.gone, "1 1", "sheet asked for")
            root.reachedEnd = true
        }
    }
}
