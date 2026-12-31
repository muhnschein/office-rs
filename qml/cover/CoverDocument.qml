// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../document"
import "../home"

Item {
    id: cover

    property Document document: Document { }
    property Item view
    property int slide: -1
    property string name
    readonly property bool sheet: document.kind === "sheet"
    readonly property bool unsaved: document.unsaved
    readonly property bool slides: document.kind === "slides"
    readonly property var at: {
        if (slide >= 0 || !view)
            return { page: Math.max(0, slide), x: 0, y: 0 }
        return view.position()
    }
    readonly property int pages: document.printedPages
    readonly property var place: document.revision > 0 && pages >= 0 ? document.whereabouts(at.page, at.x, at.y) : ({})
    readonly property real zoom: sheet ? view.zoom * width / Math.min(Screen.width, Screen.height)
                                       : width / Math.max(1, document.revision > 0 ? document.pageWidth(at.page) : 0)
    readonly property string position: {
        if (slides)
            //% "Slide %1 of %2"
            return qsTrId("office-slide-position").arg(at.page + 1).arg(document.pageCount)
        if (pages > 0)
            //% "Page %1 of %2"
            return qsTrId("office-cover-page").arg(place.printed + 1).arg(pages)
        return ""
    }

    onPagesChanged: {
        if (pages === 0)
            document.countPages()
    }
    Component.onCompleted: document.countPages()

    Item {
        id: picture

        width: parent.width
        height: parent.height - title.implicitHeight - section.implicitHeight - number.implicitHeight - 2 * Theme.paddingMedium
        clip: true

        Paper {
            id: paper

            objectName: "coverPaper"
            y: cover.slides ? Math.round((parent.height - height) / 2) : 0
            width: parent.width
            height: Math.min(parent.height, fullHeight)
            document: cover.document
            page: cover.at.page
            zoom: cover.zoom
            viewX: cover.at.x * zoom
            viewY: cover.slides ? 0 : Math.max(0, Math.min(fullHeight - height, cover.at.y * zoom))

            Shade {
                anchors.fill: parent
            }
            Sign {
                anchors {
                    right: parent.right
                    bottom: parent.bottom
                    margins: Theme.paddingMedium
                }
                name: cover.document.kind ? cover.document.kind + "-small" : ""
                size: Math.round(Theme.iconSizeSmall * 2 / 3)
                color: "white"
            }
        }
    }
    Column {
        anchors {
            top: picture.bottom
            topMargin: Theme.paddingMedium
        }
        x: Theme.paddingMedium
        width: parent.width - 2 * x

        CoverLine {
            id: title

            objectName: "coverTitle"
            font.pixelSize: Theme.fontSizeMedium
            text: cover.name.replace(/\.[^.]+$/, "")
        }
        CoverLine {
            id: section

            objectName: "coverSection"
            color: Theme.highlightColor
            text: {
                if (cover.unsaved && cover.position)
                    return cover.position
                return cover.sheet && cover.document.pageCount < 2 ? "" : cover.place.name || ""
            }
        }
        CoverLine {
            id: number

            objectName: "coverNumber"
            color: Theme.highlightColor
            text: cover.unsaved ? qsTrId("office-home-unsaved") : cover.position
        }
    }
}
