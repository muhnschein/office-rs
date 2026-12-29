// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import QtTest 1.2
import OfficeRs 1.0

Window {
    id: window

    property bool reachedEnd
    property var heard: []
    property int taps

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
        heard = []
    }

    function look() {
        var touch = test.touchEvent(area)
        touch.press(1, area, 100, 100).commit()
        touch.release(1, area, 100, 100).commit()
        same(heard.join() + taps, "1", "one finger")

        touch.press(1, area, 100, 100).commit()
        touch.stationary(1).press(2, area, 200, 100).commit()
        same(heard.join(), "began 150 100", "second finger")
        touch.stationary(1).move(2, area, 220, 100).commit()
        touch.stationary(1).move(2, area, 340, 100).commit()
        same(heard.join(), "moved 1 160 100,moved 2 220 100", "fingers going apart")
        touch.stationary(1).release(2, area, 340, 100).commit()
        same(heard.join(), "ended", "first finger lifted")
        touch.move(1, area, 300, 300).commit()
        touch.release(1, area, 300, 300).commit()
        same(heard.join() + taps + area.pressed, "1false", "finger left over")

        touch.press(1, area, 100, 100).commit()
        touch.release(1, area, 100, 100).commit()
        same(heard.join() + taps, "2", "one finger after a pinch")

        touch.press(1, area, 100, 100).press(2, area, 100, 390).commit()
        same(heard.join(), "", "one finger beside the area")
        touch.release(1, area, 100, 100).release(2, area, 100, 390).commit()

        fingers.enabled = false
        touch.press(1, area, 100, 100).press(2, area, 200, 100).commit()
        same(heard.join(), "", "two fingers on a disabled area")
        touch.release(1, area, 100, 100).release(2, area, 200, 100).commit()
        reachedEnd = true
    }

    width: 400
    height: 400
    visible: true
    onFrameSwapped: if (!reachedEnd) look()

    MouseArea {
        id: area

        anchors.fill: parent
        onClicked: ++window.taps
    }
    Fingers {
        id: fingers

        width: 400
        height: 350
        slack: 20
        onBegan: window.heard.push(["began", px, py].join(" "))
        onMoved: window.heard.push(["moved", by, px, py].join(" "))
        onEnded: window.heard.push("ended")
    }
    TestEvent {
        id: test
    }
}
