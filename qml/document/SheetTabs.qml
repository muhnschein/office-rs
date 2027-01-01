// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

SilicaListView {
    id: tabs

    property var names: []
    property int page

    signal chosen(int sheet)

    function lightPage() {
        currentIndex = page
    }

    height: Theme.itemSizeSmall
    orientation: ListView.Horizontal
    boundsBehavior: Flickable.StopAtBounds
    clip: true
    highlightMoveDuration: 200
    highlightResizeDuration: 200
    highlightRangeMode: ListView.ApplyRange
    preferredHighlightBegin: Theme.itemSizeSmall
    preferredHighlightEnd: width - Theme.itemSizeSmall
    model: names
    onModelChanged: lightPage()
    onPageChanged: lightPage()
    onWidthChanged: positionViewAtIndex(page, ListView.Contain)

    highlight: Item {
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: Theme.paddingSmall
            color: Theme.highlightColor
        }
    }
    delegate: BackgroundItem {
        id: tab

        objectName: "tab" + index
        width: word.width + 2 * Theme.paddingLarge
        height: tabs.height
        Accessible.role: Accessible.PageTab
        Accessible.name: modelData
        Accessible.selected: ListView.isCurrentItem
        onClicked: tabs.chosen(index)

        Label {
            id: word

            objectName: "name"
            anchors.centerIn: parent
            width: Math.min(implicitWidth, tabs.width / 2)
            truncationMode: TruncationMode.Fade
            textFormat: Text.PlainText
            opacity: tabs.enabled ? 1 : Theme.opacityLow
            highlighted: tab.highlighted || tab.ListView.isCurrentItem
            text: modelData
        }
    }
}
