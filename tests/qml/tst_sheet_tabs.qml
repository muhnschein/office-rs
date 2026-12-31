// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var heard: []

    width: 540
    height: 960

    Component.onCompleted: {
        tabs.forceLayout()
        var first = Find.named(tabs, "tab0"), second = Find.named(tabs, "tab1")
        Find.same(Find.named(first, "name").text + "|" + Find.named(second, "name").text, "Budget|<b>Trips</b> & more", "names as written")
        Find.same(Find.named(second, "name").textFormat, Text.PlainText, "a name is no markup")
        Find.same(Find.named(first, "name").highlighted + " " + Find.named(second, "name").highlighted, "true false", "lit name of the open sheet")
        second.clicked(null)
        Find.same(heard.join(), "1", "sheet asked for")
        Find.same(tabs.currentIndex, 0, "open sheet before the page answered")
        tabs.page = 1
        Find.same(Find.named(first, "name").highlighted + " " + Find.named(second, "name").highlighted, "false true", "lit name after the change")
        second.width = 300
        tabs.names = tabs.names.slice()
        Find.same(Find.named(tabs, "tab1").width, 300, "tabs stay when the names are the same")
        tabs.names = ["Budget 2030"].concat(tabs.names.slice(1))
        tabs.forceLayout()
        Find.same(Find.named(Find.named(tabs, "tab0"), "name").text, "Budget 2030", "new name")
        Find.same(tabs.currentIndex, 1, "open sheet after another got a new name")
        tabs.page = tabs.count - 1
        state = "last"
    }

    function step() {
        var last = Find.named(tabs, "tab" + (tabs.count - 1))
        if (!last || last.mapToItem(tabs, last.width, 0).x > tabs.width + 1)
            return
        Find.same(last.width <= tabs.width / 2 + 2 * Theme.paddingLarge, true, "a very long name leaves room for others")
        reachedEnd = true
    }

    SheetTabs {
        id: tabs

        width: parent.width
        names: ["Budget", "<b>Trips</b> & more", "Garden", "Loans", "A name that is much longer than the phone is wide, so it can't be shown as a whole"]
        onChosen: root.heard.push(sheet)
    }
    Timer {
        interval: 5
        repeat: true
        running: root.state === "last" && !root.reachedEnd
        onTriggered: root.step()
    }
}
