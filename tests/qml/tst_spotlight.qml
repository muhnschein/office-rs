// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../../qml/document"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    function part(name) {
        return Find.named(light, name)
    }

    function edge(name) {
        return Find.named(part(name), "edge")
    }

    function onPage(item) {
        var at = item.mapToItem(light, 0, 0)
        return [at.x, at.y, item.width, item.height].join(" ")
    }

    function bright(name, which) {
        var shader = edge(name)
        var at = shader.mapToItem(light, shader[which].x, shader[which].y)
        return [at.x, at.y, shader[which].z, shader[which].w].join(" ")
    }

    function reach(frame) {
        return [frame.startX, frame.startY, frame.endX, frame.endY].join(" ")
    }

    function step() {
        if (state === "" && light.opacity === 1) {
            Find.same(light.margin, Theme.paddingLarge, "margin around the selection")
            Find.same(edge("above").margin, light.margin, "margin that is painted")
            Find.same(reach(part("outside")), "10 100 510 900", "part of the page that may be bright")
            Find.same(bright("above", "first"), "80 170 200 30", "bright first line")
            Find.same(bright("above", "between"), "20 200 400 60", "bright lines between")
            Find.same(bright("above", "last"), "20 260 90 30", "bright last line")
            Find.same(onPage(edge("above")), "-5 145 450 165", "place of the painted edge")
            Find.same(bottomOf("above") + " " + topOf("below"), "310 429", "bright place of the tools")
            Find.same(edge("below").visible, false, "edge below the tools")
            flick.contentY = 40
            Find.same(bright("above", "first") + " " + bottomOf("above"), "80 140 200 30 280", "bright places follow the page")
            light.areas = [Qt.rect(10, 20, 30, 400)]
            Find.same(bright("above", "first") + " " + bright("below", "last"), "20 80 30 400 20 80 30 400", "a selection on both sides of the tools")
            Find.same(edge("below").visible, true, "edge below the tools of a tall selection")
            gap.height = 50
            Find.same(topOf("below") - bottomOf("above"), 29, "bright place of tools that are still opening")
            gap.height = 10
            Find.same(topOf("below") - bottomOf("above"), 0, "bright place before the tools are in sight")
            light.shown = false
            light.areas = []
            Find.same(bright("above", "first"), "20 80 30 400", "bright place while the shade fades away")
            state = "fading"
        } else if (state === "fading" && !light.visible) {
            Find.same(light.opacity, 0, "shade once it is gone")
            reachedEnd = true
        }
    }

    function topOf(name) {
        return part(name).mapToItem(light, 0, 0).y
    }

    function bottomOf(name) {
        return topOf(name) + part(name).height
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
