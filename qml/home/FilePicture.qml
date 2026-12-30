// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: picture

    property string source
    property string kind
    property bool shaded
    property bool dimmed
    property bool highlighted
    property string loaded
    readonly property int side: Math.ceil(shaded ? Screen.width / 3 : Screen.width)
    readonly property bool shown: image.status === Image.Ready
    readonly property real signSize: Math.max(28, Math.round(Math.min(width, height) / 56) * 28)

    clip: true

    Rectangle {
        anchors.fill: parent
        visible: !picture.shown
        color: Theme.rgba(Theme.highlightBackgroundColor, Theme.highlightBackgroundOpacity / 3)
    }
    Rectangle {
        anchors.fill: parent
        visible: picture.shown
        opacity: image.opacity
        color: "white"
    }
    Image {
        id: image

        objectName: "picture"
        width: parent.width
        height: width
        sourceSize: Qt.size(picture.side, picture.side)
        opacity: picture.dimmed ? Theme.opacityLow : 1
        source: picture.loaded
    }
    Image {
        visible: false
        sourceSize: Qt.size(picture.side, picture.side)
        asynchronous: true
        source: picture.source
        onStatusChanged: {
            if (status !== Image.Loading)
                picture.loaded = status === Image.Ready ? picture.source : ""
        }
    }
    Rectangle {
        anchors.fill: parent
        visible: picture.shaded && picture.shown
        gradient: Gradient {
            GradientStop { position: 0.48; color: Qt.rgba(0, 0, 0, 0) }
            GradientStop { position: 0.78; color: Qt.rgba(0, 0, 0, 0.72) }
            GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0.92) }
        }
    }
    Sign {
        objectName: "smallSign"
        anchors {
            right: parent.right
            bottom: parent.bottom
            margins: Theme.paddingMedium
        }
        visible: picture.shaded && picture.shown
        name: picture.kind ? picture.kind + "-small" : ""
        size: Math.round(Theme.iconSizeSmall * 2 / 3)
        color: "white"
        highlighted: picture.highlighted
    }
    Sign {
        objectName: "largeSign"
        anchors.centerIn: parent
        visible: !picture.shown
        opacity: image.opacity
        name: picture.kind ? picture.kind + "-large" : ""
        size: picture.signSize
        highlighted: picture.highlighted
    }
}
