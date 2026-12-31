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
    property var show: []
    property string name
    readonly property bool sheet: document.kind === "sheet"
    readonly property bool unsaved: document.unsaved
    readonly property bool slides: document.kind === "slides"
    readonly property var at: {
        if (show.length > 0 || !view)
            return { page: show[0] || 0, x: 0, y: 0 }
        return view.position()
    }
    readonly property real zoom: sheet ? view.zoom * width / Math.min(Screen.width, Screen.height)
                                       : width / Math.max(1, document.revision > 0 ? document.pageWidth(at.page) : 0)
    readonly property real step: (document.revision > 0 ? document.pageHeight(at.page) * zoom : height) + Theme.paddingSmall

    Item {
        id: picture

        width: parent.width
        height: parent.height - title.implicitHeight - unsavedLine.implicitHeight - 2 * Theme.paddingMedium
        clip: true

        Item {
            id: papers

            anchors.fill: parent

            Repeater {
                model: cover.slides ? Math.min(cover.show.length || cover.document.pageCount - cover.at.page, Math.ceil(picture.height / Math.max(1, cover.step))) : 1

                Paper {
                    objectName: "coverPaper"
                    y: index * cover.step
                    width: parent.width
                    height: Math.min(parent.height, fullHeight)
                    document: cover.document
                    page: cover.show.length > 0 ? cover.show[index] : cover.at.page + index
                    zoom: cover.zoom
                    viewX: cover.at.x * zoom
                    viewY: cover.slides ? 0 : Math.max(0, Math.min(fullHeight - height, cover.at.y * zoom))
                }
            }
        }
        Shade {
            sheet: papers
        }
        Sign {
            objectName: "coverSign"
            anchors {
                right: parent.right
                bottom: parent.bottom
                margins: Theme.paddingMedium
            }
            name: cover.document.kind ? cover.document.kind + "-large" : ""
            size: Theme.iconSizeMedium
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
            id: unsavedLine

            objectName: "coverUnsaved"
            color: Theme.highlightColor
            text: cover.unsaved ? qsTrId("office-home-unsaved") : ""
        }
    }
}
