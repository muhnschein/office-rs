// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: light

    property bool shown
    property Flickable flick: Flickable { }
    property Item menu: Item {
        property real paperAbove
        property real toolsHeight
    }
    property var areas: []
    property var lit: []
    property real margin: Theme.paddingLarge
    readonly property real menuTop: flick.y - flick.contentY + menu.y + menu.paperAbove
    readonly property real menuBottom: menuTop + Math.max(0, Math.min(menu.toolsHeight, menu.height - menu.paperAbove))

    function around(areas) {
        var left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity
        areas.forEach(function(area) {
            left = Math.min(left, area.x)
            top = Math.min(top, area.y)
            right = Math.max(right, area.x + area.width)
            bottom = Math.max(bottom, area.y + area.height)
        })
        return areas.length > 0 ? Qt.rect(left, top, right - left, bottom - top) : Qt.rect(0, 0, 0, 0)
    }

    function spot(area) {
        return Qt.vector4d(flick.x + area.x - flick.contentX, flick.y + area.y - flick.contentY, area.width, area.height)
    }

    function follow() {
        if (shown)
            lit = areas
    }

    anchors.fill: parent
    opacity: shown ? 1 : 0
    visible: opacity > 0
    onShownChanged: follow()
    onAreasChanged: follow()

    Behavior on opacity { FadeAnimation { } }

    ShaderEffect {
        readonly property vector4d first: light.spot(light.around(light.lit.slice(0, 1)))
        readonly property vector4d between: light.spot(light.around(light.lit.slice(1, -1)))
        readonly property vector4d last: light.spot(light.around(light.lit.slice(-1)))
        readonly property vector4d page: Qt.vector4d(light.flick.x, light.flick.y, light.flick.width, light.flick.height)
        readonly property point size: Qt.point(width, height)
        readonly property point menu: Qt.point(light.menuTop, light.menuBottom)
        readonly property real margin: light.margin
        readonly property color dimmer: Theme.rgba(Theme.highlightDimmerColor, 1 - Theme.opacityLow)

        anchors.fill: parent
        fragmentShader: "
            varying highp vec2 qt_TexCoord0;
            uniform lowp float qt_Opacity;
            uniform highp vec4 first;
            uniform highp vec4 between;
            uniform highp vec4 last;
            uniform highp vec4 page;
            uniform highp vec2 size;
            uniform highp vec2 menu;
            uniform highp float margin;
            uniform lowp vec4 dimmer;
            highp float away(highp vec4 area, highp vec2 at) {
                highp vec2 past = max(abs(at - area.xy - area.zw / 2.0) - area.zw / 2.0, 0.0);
                return area.w > 0.0 ? length(past) : 1.0e4;
            }
            void main() {
                highp vec2 at = qt_TexCoord0 * size;
                highp float near = min(away(first, at), min(away(between, at), away(last, at)));
                lowp float dim = at.y < menu.x || at.y >= menu.y ? smoothstep(margin - 0.5, margin + 0.5, near) : 0.0;
                bool inside = all(greaterThanEqual(at, page.xy)) && all(lessThan(at, page.xy + page.zw));
                gl_FragColor = dimmer * (inside ? dim : 1.0) * qt_Opacity;
            }"
    }
}
