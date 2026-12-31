// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

InteractionHintLabel {
    property bool away
    readonly property bool shown: counter.active && !away

    function putAway() {
        if (!shown)
            return
        away = true
        counter.increase()
    }

    function learned() {
        counter.exhaust()
        away = true
    }

    //% "Tap a slide for full screen.\nHold it for tools."
    text: qsTrId("office-slides-hint")
    topMargin: Theme.itemSizeMedium
    gradient: Gradient {
        GradientStop { position: 0; color: "transparent" }
        GradientStop { position: 0.2; color: backgroundColor }
    }
    opacity: shown ? 1 : 0
    visible: opacity > 0
    Behavior on opacity {
        FadeAnimation {}
    }

    FirstTimeUseCounter {
        id: counter

        key: "/apps/harbour-alcedo/hints/slides"
        limit: 2
    }
}
