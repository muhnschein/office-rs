// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property string heard
    readonly property var pageStack: ({ pop: function() { root.heard += "pop" } })

    width: 540
    height: 960

    function press(button, wanted) {
        heard = ""
        button.clicked(null)
        Find.same(heard, wanted, "heard from " + button.objectName)
    }

    function checkRows() {
        ["bold", "fillDown", "insertRows", "insertRowsBelow", "deleteRows", "columnWidth"].forEach(function(name) {
            press(Find.named(more, name), name + "=pop")
        })
        Find.same(Find.named(more, "insertColumns"), null, "row for new columns")
    }

    function checkState() {
        var value = Find.named(Find.named(more, "bold"), "value")
        Find.same(value.text, "", "state of plain cells")
        more.bold = true
        value = Find.named(Find.named(more, "bold"), "value")
        Find.same(value.text, "On", "state of bold cells")
        Find.same(value.color.toString(), Theme.highlightColor.toString(), "colour of the state")
    }

    function checkCount() {
        Find.same(Find.named(Find.named(more, "deleteRows"), "name").text, "Delete 5 rows", "words for five rows")
        more.rows = 1
        Find.same(Find.named(Find.named(more, "deleteRows"), "name").text, "Delete 1 row", "words for one row")
    }

    function checkSort() {
        var sort = Find.named(more, "sort")
        press(sort, "")
        Find.same(sort.menuOpen, true, "menu of the row Sort")
        var menu = sort.openMenu();
        ["sortUp", "sortDown"].forEach(function(name) {
            press(Find.named(menu, name), name + "=ABpop")
        })
    }

    SheetMorePage {
        id: more

        width: 540
        height: 960
        rows: 5
        column: "AB"
        onPicked: root.heard += name + "=" + value
    }

    Component.onCompleted: {
        checkRows()
        checkState()
        checkCount()
        checkSort()
        reachedEnd = true
    }
}
