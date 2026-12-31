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
    readonly property var parts: [around(lit.slice(0, 1)), around(lit.slice(1, -1)), around(lit.slice(-1))]
    readonly property rect hole: spread(around(lit), margin + 1)
    readonly property real menuTop: menu.y + menu.paperAbove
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

    function spread(area, by) {
        return area.height > 0 ? Qt.rect(area.x - by, area.y - by, area.width + 2 * by, area.height + 2 * by) : area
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

    DimFrame {
        objectName: "outside"
        anchors.fill: parent
        hole: Qt.rect(light.flick.x, light.flick.y, light.flick.width, light.flick.height)
    }
    Item {
        x: light.flick.x
        y: light.flick.y
        width: light.flick.width
        height: light.flick.height
        clip: true

        Item {
            x: -light.flick.contentX
            y: -light.flick.contentY

            Repeater {
                model: 2

                DimFrame {
                    id: side

                    objectName: index === 0 ? "above" : "below"
                    x: -light.flick.width
                    y: index === 0 ? light.menuTop - height : light.menuBottom - Math.min(1, light.menuBottom - light.menuTop)
                    width: light.flick.contentWidth + 2 * light.flick.width
                    height: 2 * light.flick.height
                    hole: light.hole

                    ShaderEffect {
                        function spot(area) {
                            return Qt.vector4d(area.x - side.x - x, area.y - side.y - y, area.width, area.height)
                        }

                        readonly property vector4d first: spot(light.parts[0])
                        readonly property vector4d between: spot(light.parts[1])
                        readonly property vector4d last: spot(light.parts[2])
                        readonly property point size: Qt.point(width, height)
                        readonly property real margin: light.margin
                        readonly property color dimmer: side.color

                        objectName: "edge"
                        x: side.startX
                        y: side.startY
                        width: side.endX - side.startX
                        height: side.endY - side.startY
                        visible: width > 0 && height > 0
                        fragmentShader: "
                            varying highp vec2 qt_TexCoord0;
                            uniform lowp float qt_Opacity;
                            uniform highp vec4 first;
                            uniform highp vec4 between;
                            uniform highp vec4 last;
                            uniform highp vec2 size;
                            uniform highp float margin;
                            uniform lowp vec4 dimmer;
                            highp float away(highp vec4 area, highp vec2 at) {
                                highp vec2 past = max(abs(at - area.xy - area.zw / 2.0) - area.zw / 2.0, 0.0);
                                return area.w > 0.0 ? length(past) : 1.0e4;
                            }
                            void main() {
                                highp vec2 at = qt_TexCoord0 * size;
                                highp float near = min(away(first, at), min(away(between, at), away(last, at)));
                                gl_FragColor = dimmer * smoothstep(margin - 0.5, margin + 0.5, near) * qt_Opacity;
                            }"
                    }
                }
            }
        }
    }
}
