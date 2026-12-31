// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import Alcedo 1.0

Window {
    id: window

    property bool reachedEnd
    property bool begun
    property int step
    readonly property var steps: [
        { x: 300, y: 50, colour: "#1f4e78", what: "heading row" },
        { x: 300, y: 80, colour: "#ffc7ce", what: "rent" },
        { gapAt: 64, gapHeight: 100, x: 300, y: 50, colour: "#1f4e78", what: "heading row above the gap" },
        { x: 300, y: 114, colour: "#00ff00", what: "gap" },
        { x: 300, y: 180, colour: "#ffc7ce", what: "rent below the gap" },
        { gapHeight: 0, viewY: 60, x: 300, y: 20, colour: "#ffc7ce", what: "rent scrolled up" },
        { viewX: 150, viewY: 0, x: 500, y: 80, colour: "#ffffff", what: "total scrolled left" },
        { zoom: 3, viewX: 0, viewY: 0, x: 400, y: 120, colour: "#ffc7ce", never: "#00ff00", what: "rent on the first picture after the zoom changed" },
        { zoom: 2, zooming: true, x: 300, y: 80, colour: "#ffc7ce", never: "#00ff00", what: "rent while two fingers zoom out" },
        { zoom: 1, x: 150, y: 40, colour: "#ffc7ce", never: "#00ff00", what: "rent after they went far" },
        { zoom: 2, zooming: false, x: 300, y: 80, colour: "#ffc7ce", never: "#00ff00", what: "rent back at the first zoom" },
        { resting: true, viewY: 60, x: 300, y: 50, colour: "#1f4e78", never: "#ffc7ce", filled: false, what: "heading row in a view at rest" },
        { resting: false, x: 300, y: 50, colour: "#ffc7ce", filled: true, what: "rent once the view is wanted again" },
        { page: 1, viewY: 0, viewX: 0, x: 300, y: 50, colour: "#ffffff", never: "#1f4e78", what: "second sheet" }
    ]

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }

    function begin() {
        if (doc.status === "ready" && surface.width > 0 && surface.height > 0 && !begun) {
            begun = true
            look()
        }
    }

    function look() {
        var wanted = steps[step]
        for (var name in { page: 0, zoom: 0, zooming: 0, viewX: 0, viewY: 0, gapAt: 0, gapHeight: 0, resting: 0 }) {
            if (wanted[name] !== undefined)
                view[name] = wanted[name]
        }
        surface.grabToImage(function(result) { grabbed.show(result) })
    }

    function judge(colour) {
        var wanted = steps[step]
        if (wanted.never)
            same(Qt.colorEqual(colour, wanted.never), false, "wrong colour at " + wanted.what)
        if (Qt.colorEqual(colour, wanted.colour) && (wanted.filled === undefined || wanted.filled === view.filled))
            ++step
        if (step < steps.length)
            look()
        else
            reachedEnd = true
    }

    width: 600
    height: 400
    visible: true

    Rectangle {
        id: surface

        anchors.fill: parent
        color: "#00ff00"
        onWidthChanged: window.begin()
        onHeightChanged: window.begin()

        PageView {
            id: view

            anchors.fill: parent
            document: doc.number
            revision: doc.revision
            page: 0
            zoom: 2
        }
    }

    Image {
        id: grabbed

        property var result

        function show(next) {
            result = next
            source = next.url
        }

        z: -1
        onStatusChanged: {
            if (status !== Image.Ready)
                return
            var at = window.steps[window.step]
            var context = canvas.getContext("2d")
            context.drawImage(grabbed, 0, 0)
            var pixel = context.getImageData(at.x, at.y, 1, 1).data
            window.judge(Qt.rgba(pixel[0] / 255, pixel[1] / 255, pixel[2] / 255, 1))
        }
    }

    Canvas {
        id: canvas

        z: -1
        width: 600
        height: 400
        renderTarget: Canvas.Image
        renderStrategy: Canvas.Immediate
    }

    Document {
        id: doc

        path: Qt.resolvedUrl("../../documents/budget.xlsx").toString().replace("file://", "")
        layoutWidth: 300
        onStatusChanged: {
            if (status !== "ready")
                return
            window.same(kind, "sheet", "kind")
            window.same(pageCount, 2, "sheets")
            window.same(pageName(1), "Rows", "second sheet")
            window.same(columns(0, 0, 10)[0].name, "A", "first column")
            window.same(rows(0, 50, 60)[0].name, "3", "third row")
            window.same(place(0, 0, 0, 150, 45).text, "820,00 €", "rent")
            window.begin()
        }
    }
}
