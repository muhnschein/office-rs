// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    property int step
    property string text
    property string before
    property var late
    property bool awake: Qt.application.active

    function isNewest() {
        return step > 0 ? Clipboard.text === before : text !== "" && Clipboard.text === text
    }

    function ask(asked) {
        step = asked
        before = Clipboard.text
    }

    function refuse(asked) {
        if (asked === step)
            step = 0
    }

    function take(asked, made) {
        late = { step: asked, text: made }
        settle()
    }

    function settle() {
        if (!late || !awake)
            return
        var made = late
        late = undefined
        text = ""
        if (Clipboard.text === before) {
            text = made.text
            Clipboard.text = made.text
            before = Clipboard.text
        }
        if (made.step >= step)
            step = 0
    }

    onAwakeChanged: settle()
}
