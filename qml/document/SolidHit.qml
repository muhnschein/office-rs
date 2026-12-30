// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

ShaderEffect {
    id: hit

    property Item paper
    property rect place
    readonly property real viewX: paper ? paper.viewX : 0
    readonly property real viewY: paper ? paper.viewY : 0
    property color hue: Theme.highlightBackgroundColor
    readonly property bool isBright: 0.299 * hue.r + 0.587 * hue.g + 0.114 * hue.b > 0.55
    property color ink: isBright ? "black" : "white"
    property variant source: ShaderEffectSource {
        sourceItem: hit.paper
        sourceRect: Qt.rect(hit.x - hit.viewX, hit.y - hit.viewY, hit.width, hit.height)
    }

    x: Math.max(place.x, viewX)
    y: Math.max(place.y, viewY)
    width: paper ? Math.max(0, Math.min(place.x + place.width, viewX + paper.width) - x) : 0
    height: paper ? Math.max(0, Math.min(place.y + place.height, viewY + paper.height) - y) : 0
    visible: width > 0 && height > 0

    fragmentShader: "
        varying highp vec2 qt_TexCoord0;
        uniform sampler2D source;
        uniform lowp vec4 hue;
        uniform lowp vec4 ink;
        uniform lowp float qt_Opacity;

        void main() {
            highp vec3 one = texture2D(source, vec2(0.03, 0.08)).rgb;
            highp vec3 two = texture2D(source, vec2(0.97, 0.08)).rgb;
            highp vec3 three = texture2D(source, vec2(0.97, 0.92)).rgb;
            highp vec3 ground = max(min(one, two), min(max(one, two), three));
            highp vec3 here = texture2D(source, qt_TexCoord0).rgb;
            highp float most = max(distance(ground, vec3(0.0)), distance(ground, vec3(1.0)));
            lowp float share = clamp(1.4 * distance(here, ground) / most, 0.0, 1.0);
            gl_FragColor = vec4(mix(hue.rgb, ink.rgb, share), 1.0) * qt_Opacity;
        }"
}
