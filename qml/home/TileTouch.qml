// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: touch

    property Item drag
    property int above
    property int row: -1
    property var tileAt: function(x, y) { return null }

    function press(x, y) {
        var tile = tileAt(x, y)
        row = tile ? tile.row : -1
    }

    function tap(x, y) {
        var tile = tileAt(x, y)
        if (tile && tile.row === row)
            tile.chosen()
    }

    function hold(x, y) {
        if (row >= 0)
            drag.begin(touch, row + above, x, y)
    }

    anchors.fill: parent
    z: -1
    highlightedColor: "transparent"
    onPressed: press(mouse.x, mouse.y)
    onClicked: tap(mouse.x, mouse.y)
    onPressAndHold: hold(mouse.x, mouse.y)
    onPositionChanged: drag.move(touch, mouse.x, mouse.y)
    onReleased: drag.letGo(touch)
    onCanceled: drag.letGo(touch)
}
