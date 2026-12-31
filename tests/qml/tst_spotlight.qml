// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    readonly property var shade: light.children[0]

    function rect(area) {
        return [area.x, area.y, area.z, area.w].join(" ")
    }

    function step() {
        if (state === "" && light.opacity === 1) {
            Find.same(light.margin, Theme.paddingLarge, "margin around the selection")
            Find.same(shade.margin, light.margin, "margin that is painted")
            Find.same(rect(shade.first), "80 170 200 30", "bright first line")
            Find.same(rect(shade.between), "20 200 400 60", "bright lines between")
            Find.same(rect(shade.last), "20 260 90 30", "bright last line")
            Find.same(rect(shade.page), "10 100 500 800", "part of the page that may be bright")
            Find.same([shade.menu.x, shade.menu.y].join(" "), "310 430", "bright place of the tools")
            flick.contentY = 40
            Find.same(rect(shade.first) + " " + shade.menu.x, "80 140 200 30 280", "bright places follow the page")
            light.areas = [Qt.rect(10, 20, 30, 40)]
            Find.same(rect(shade.first) + " " + rect(shade.last), "20 80 30 40 20 80 30 40", "a selection of one line")
            gap.height = 50
            Find.same(shade.menu.y - shade.menu.x, 30, "bright place of tools that are still opening")
            gap.height = 10
            Find.same(shade.menu.y - shade.menu.x, 0, "bright place before the tools are in sight")
            light.shown = false
            light.areas = []
            Find.same(rect(shade.first), "20 80 30 40", "bright place while the shade fades away")
            state = "fading"
        } else if (state === "fading" && !light.visible) {
            Find.same(light.opacity, 0, "shade once it is gone")
            reachedEnd = true
        }
    }

    width: 540
    height: 960

    Flickable {
        id: flick

        x: 10
        y: 100
        width: 500
        height: 800
        contentWidth: 600
        contentHeight: 3000
        contentY: 10

        Item {
            id: gap

            property real paperAbove: 20
            property real toolsHeight: 120

            y: 200
            height: 140
        }
    }
    Spotlight {
        id: light

        shown: false
        flick: flick
        menu: gap
        areas: [Qt.rect(70, 80, 200, 30), Qt.rect(10, 110, 400, 30), Qt.rect(10, 140, 300, 30), Qt.rect(10, 170, 90, 30)]
        Component.onCompleted: shown = true
    }
    Timer {
        interval: 5
        repeat: true
        running: !root.reachedEnd
        onTriggered: root.step()
    }
}
