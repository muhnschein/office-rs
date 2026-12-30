// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

Item {
    id: body

    property Document document: Document { }
    property string title
    property real enlarged: 1
    readonly property real fit: width / Math.max(1, document.revision > 0 ? document.pageWidth(0) : 0)
    readonly property real zoom: fit * enlarged
    readonly property bool dragging: pinch.active
    readonly property int count: document.pageCount
    readonly property real slideWidth: size(zoom).x
    readonly property real slideHeight: size(zoom).y
    readonly property real labelHeight: Theme.itemSizeExtraSmall
    readonly property real step: slideHeight + labelHeight
    readonly property real near: Theme.itemSizeHuge
    readonly property int atOnce: Math.min(count, Math.ceil((flick.height + 2 * near) / (size(fit).y + labelHeight)) + 1)
    readonly property int first: Math.max(0, Math.min(count - atOnce, at(flick.contentY - near)))

    property int shownLast: -1
    property real placedAt
    property var place: ({ x: 0, y: -1, slide: 0 })

    function position() {
        if (flick.contentY < header.height)
            return { page: 0, x: 0, y: 0 }
        var slide = at(flick.contentY)
        var above = flick.contentY - top(slide)
        var shown = step - above
        var next = slide + 1 < count && above > step / 2 && Math.min(step, height - shown) >= shown
        return { page: next ? slide + 1 : slide, x: 0, y: (next ? above - step : above) / zoom }
    }

    function moveTo(slide, x, y) {
        var wanted = slide === 0 && y <= 0 ? 0 : top(slide) + y * zoom
        flick.contentY = Math.max(0, Math.min(wanted, flick.contentHeight - flick.height))
    }

    onEnlargedChanged: shownLast = -1

    function size(zoom) {
        var open = document.revision > 0
        return {
            x: open ? Math.ceil(document.pageWidth(0) * zoom) : 0,
            y: open ? Math.ceil(document.pageHeight(0) * zoom) : 0
        }
    }

    function at(y) {
        return Math.max(0, Math.min(count - 1, Math.floor(y / step)))
    }

    function remember() {
        if (placedAt === fit)
            place = pinch.toPaper(flick.contentX, flick.contentY)
    }

    function putBack() {
        if (placedAt === fit)
            return
        var spot = pinch.toContent(place)
        flick.contentX = Math.max(0, Math.min(spot.x, size(zoom).x - flick.width))
        flick.contentY = place.y < 0 ? 0 : Math.max(0, Math.min(spot.y, flick.contentHeight - flick.height))
        placedAt = fit
        remember()
        if (shownLast >= 0)
            reveal(shownLast)
    }

    function top(slide) {
        return slide * step
    }

    function show(slide) {
        var page = pageStack.push(Qt.resolvedUrl("../pages/SlidePage.qml"), { document: document, from: slide })
        shownLast = slide
        page.currentChanged.connect(function() {
            shownLast = page.current
            reveal(shownLast)
        })
    }

    function reveal(slide) {
        var place = Math.max(top(slide) + slideHeight - flick.height, flick.contentY)
        place = Math.min(place, top(slide), flick.contentHeight - flick.height)
        flick.contentY = Math.max(0, place)
    }

    PageHeader {
        id: header

        objectName: "header"
        title: body.title
        //% "%n slides"
        description: qsTrId("office-document-slides", body.document.pageCount)
    }
    WideFlick {
        id: flick

        objectName: "flick"
        anchors {
            fill: parent
            topMargin: header.height
        }
        clip: true
        interactive: !pinch.active
        contentWidth: body.enlarged > 1 ? body.slideWidth : width
        contentHeight: body.top(body.count)
        onContentXChanged: body.remember()
        onContentYChanged: body.remember()
        onContentHeightChanged: body.putBack()
        onMovementStarted: body.shownLast = -1
        onHeightChanged: if (body.shownLast >= 0) body.reveal(body.shownLast)

        Touch {
            objectName: "touch"
            width: flick.contentWidth
            height: flick.contentHeight
            onPressed: flick.press(mouse.x)
            onPositionChanged: flick.steer(mouse.x)
            onTapped: body.show(body.at(py))
        }
        Repeater {
            model: body.atOnce

            Item {
                id: slide

                readonly property int number: body.first + (index - body.first % body.atOnce + body.atOnce) % body.atOnce
                readonly property real above: Math.floor(flick.contentY - y)

                x: flick.contentX
                y: body.top(number)
                width: flick.width
                height: body.step

                Paper {
                    id: paper

                    objectName: "slide"
                    y: Math.max(0, Math.min(fullHeight, slide.above))
                    width: parent.width
                    height: Math.max(0, Math.min(fullHeight, slide.above + Math.ceil(flick.height)) - y)
                    document: slide.above < body.slideHeight + body.near && slide.above + flick.height > -body.near ? body.document : null
                    page: slide.number
                    zoom: body.zoom
                    zooming: pinch.active
                    viewX: flick.contentX
                    viewY: y
                }
                Label {
                    x: Theme.horizontalPageMargin
                    y: body.slideHeight
                    height: body.labelHeight
                    verticalAlignment: Text.AlignVCenter
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: Theme.secondaryColor
                    text: slide.number + 1
                }
                Label {
                    objectName: "hasNotes"
                    anchors {
                        right: parent.right
                        rightMargin: Theme.horizontalPageMargin
                    }
                    y: body.slideHeight
                    height: body.labelHeight
                    verticalAlignment: Text.AlignVCenter
                    font.pixelSize: Theme.fontSizeExtraSmall
                    color: Theme.secondaryColor
                    //% "Notes"
                    text: body.document.revision > 0 && body.document.hasNotes(slide.number) ? qsTrId("office-slide-notes") : ""
                }
            }
        }

        VerticalScrollDecorator { }
        HorizontalScrollDecorator { }
    }

    PinchZoom {
        id: pinch

        objectName: "pinch"
        anchors.fill: flick
        flick: flick
        zoom: body.zoom
        least: body.fit
        most: body.fit * 5
        toPaper: function(x, y) {
            var slide = body.at(y)
            var inside = Math.min(y - body.top(slide), body.slideHeight)
            return { x: x / body.zoom, y: inside / body.zoom, slide: slide }
        }
        toContent: function(spot) { return { x: spot.x * body.zoom, y: body.top(spot.slide) + spot.y * body.zoom } }
        onStretched: body.enlarged = to > body.fit * 1.01 ? to / body.fit : 1
    }
}
