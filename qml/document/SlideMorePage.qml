// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page

    property QtObject document
    readonly property var look: document && document.look ? document.look : ({})
    readonly property var slide: document && document.slide ? document.slide : ({})
    readonly property int count: document ? document.pageCount : 0

    signal asked(string name)
    signal formatted(string name)
    signal changed(string name)

    allowedOrientations: Orientation.All

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height + Theme.paddingLarge

        Column {
            id: column

            width: parent.width

            PageHeader {
                title: qsTrId("office-text-more")
            }
            Column {
                width: parent.width
                visible: !!page.slide.frame

                SectionHeader {
                    text: qsTrId("office-text-more-text")
                }
                SignRow {
                    objectName: "underline"
                    sign: "../icons/underline.svg"
                    text: qsTrId("office-text-underline")
                    highlighted: down || page.look.underline === true
                    onClicked: page.formatted("underline")
                }
                SignRow {
                    objectName: "highlight"
                    sign: "../icons/highlight.svg"
                    text: qsTrId("office-text-highlight")
                    value: swatch.length > 0 ? "" : qsTrId("office-text-highlight-none")
                    swatch: page.look.highlight || ""
                    onClicked: page.asked("highlight")
                }
                SignRow {
                    objectName: "clear"
                    sign: "../icons/clear.svg"
                    text: qsTrId("office-text-clear")
                    onClicked: page.formatted("clear")
                }
            }
            SectionHeader {
                //% "Slide"
                text: qsTrId("office-slide-more")
            }
            SignRow {
                objectName: "new"
                sign: "../icons/slide-new.svg"
                //% "New slide"
                text: qsTrId("office-slide-new")
                onClicked: page.changed("new")
            }
            SignRow {
                objectName: "duplicate"
                sign: "../icons/slide-duplicate.svg"
                //% "Duplicate slide"
                text: qsTrId("office-slide-duplicate")
                onClicked: page.changed("duplicate")
            }
            SignRow {
                objectName: "move"
                visible: page.count > 1
                sign: "../icons/slide-move.svg"
                //% "Move slide"
                text: qsTrId("office-slide-move")
                //% "%1 of %2"
                value: qsTrId("office-slide-place").arg(page.slide.page + 1).arg(page.count)
                onClicked: page.asked("move")
            }
            SignRow {
                objectName: "hide"
                sign: page.slide.hidden ? "../icons/slide-show.svg" : "../icons/slide-hide.svg"
                text: page.slide.hidden
                      //% "Show slide"
                      ? qsTrId("office-slide-show")
                      //% "Hide slide"
                      : qsTrId("office-slide-hide")
                onClicked: page.changed("hide")
            }
            SignRow {
                objectName: "delete"
                visible: page.count > 1
                sign: "../icons/slide-delete.svg"
                //% "Delete slide"
                text: qsTrId("office-slide-delete")
                onClicked: page.changed("delete")
            }
        }

        VerticalScrollDecorator { }
    }
}
