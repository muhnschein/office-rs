// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import QtTest 1.2
import Alcedo 1.0

Window {
    id: window

    property bool reachedEnd
    property var heard: []
    property var ways: []
    property int taps
    property int frames
    property bool begun
    property bool apart
    property var touch: test.touchEvent(area)

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
        heard = []
    }

    function look() {
        begun = true
        touch.press(1, area, 100, 100).commit()
        touch.release(1, area, 100, 100).commit()
        same(heard.join() + taps, "1", "one finger")
        same(ways.join(), "0 0 false", "way of a finger that taps")

        ways = []
        touch.press(1, area, 100, 100).commit()
        touch.move(1, area, 103, 140).commit()
        same(ways.join(), "0 0 false,3 40 false", "way of one finger, told before the area below hears of it")
        touch.release(1, area, 103, 140).commit()
        taps = 1

        touch.press(1, area, 100, 100).commit()
        touch.stationary(1).press(2, area, 200, 100).commit()
        same(heard.join(), "began 150 100", "second finger")
        frames = 0
        for (var x = 220; x <= 280; x += 2)
            touch.stationary(1).move(2, area, x, 100).commit()
        apart = true
        goOnOnce()
    }

    function goOnOnce() {
        if (apart && heard[heard.length - 1] === "moved 1.5 190 100")
            goOn()
    }

    function goOn() {
        apart = false
        same(heard.length <= frames, true, "at most one place for each frame")
        touch.stationary(1).move(2, area, 340, 100).commit()
        touch.stationary(1).release(2, area, 340, 100).commit()
        same(heard.join(), "moved 2 220 100,ended", "first finger lifted before the next frame")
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
    onFrameSwapped: {
        ++frames
        if (begun)
            goOnOnce()
        else
            look()
    }

    MouseArea {
        id: area

        property bool moved

        anchors.fill: parent
        onPressed: moved = false
        onPositionChanged: moved = true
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
        onLed: window.ways.push([dx, dy, area.moved].join(" "))
    }
    TestEvent {
        id: test
    }
}
