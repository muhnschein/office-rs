// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Rectangle {
    id: caret

    property var place
    property bool blinks
    property bool dark

    function light() {
        dark = false
        if (blink.running)
            blink.restart()
    }

    opacity: dark ? 0 : 1
    onPlaceChanged: light()
    onBlinksChanged: light()

    Timer {
        id: blink

        interval: 800
        repeat: true
        running: caret.blinks && caret.visible && Qt.application.active
        onTriggered: caret.dark = !caret.dark
    }
}
