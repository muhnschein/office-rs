// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Canvas {
    property string path
    property color color: Theme.primaryColor

    width: Theme.iconSizeSmallPlus
    height: width
    onPathChanged: requestPaint()
    onColorChanged: requestPaint()
    onPaint: {
        var context = getContext("2d")
        context.reset()
        context.scale(width / 24, height / 24)
        context.strokeStyle = color
        context.lineWidth = 1.1
        context.lineCap = "round"
        context.lineJoin = "round"
        context.path = path
        context.stroke()
    }
}
