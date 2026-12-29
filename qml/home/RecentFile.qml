// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

ListItem {
    id: item

    property string path
    property string fileName
    property string kind
    property string place
    property string presence: "here"
    property int page
    property int pages
    property real seen
    property date now: new Date()
    readonly property var types: ({
        text: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        sheet: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        slides: "application/vnd.openxmlformats-officedocument.presentationml.presentation"
    })
    readonly property bool missing: presence !== "here"

    function placeText() {
        if (kind === "slides")
            //% "Slide %1 of %2"
            return qsTrId("office-recent-slide").arg(page + 1).arg(pages)
        if (kind === "sheet")
            //% "Sheet %1"
            return qsTrId("office-recent-sheet").arg(place)
        if (place)
            //% "“%1”"
            return qsTrId("office-recent-heading").arg(place)
        //% "Text document"
        return qsTrId("office-recent-text")
    }

    function timeText() {
        var then = new Date(seen * 1000)
        var days = Math.round((midnight(now) - midnight(then)) / 86400000)
        if (days === 0)
            //% "today %1"
            return qsTrId("office-recent-today").arg(Format.formatDate(then, Formatter.TimeValue))
        if (days === 1)
            //% "yesterday"
            return qsTrId("office-recent-yesterday")
        var sameYear = then.getFullYear() === now.getFullYear()
        return Format.formatDate(then, sameYear ? Formatter.DateMediumWithoutYear : Formatter.DateMedium)
    }

    function midnight(date) {
        return new Date(date.getFullYear(), date.getMonth(), date.getDate())
    }

    function describe() {
        switch (presence) {
        case "gone":
            //% "File not found"
            return qsTrId("office-recent-gone")
        case "card-out":
            //% "Memory card not inserted"
            return qsTrId("office-recent-card-out")
        default:
            var parts = { "%1": placeText(), "%2": timeText() }
            //% "%1, %2"
            return qsTrId("office-recent-place-and-time").replace(/%[12]/g, function(part) { return parts[part] })
        }
    }

    function forget() {
        var gone = path
        //% "Removed from the list"
        remorseAction(qsTrId("office-recent-forgotten"), function() { Recent.forget(gone) })
    }

    ListView.onRemove: animateRemoval()
    contentHeight: Theme.itemSizeLarge
    menu: Component {
        ContextMenu {
            MenuItem {
                objectName: "forget"
                //% "Remove from list"
                text: qsTrId("office-recent-forget")
                onClicked: item.forget()
            }
        }
    }

    Image {
        id: icon

        anchors {
            left: parent.left
            leftMargin: Theme.horizontalPageMargin
            verticalCenter: parent.verticalCenter
        }
        opacity: item.missing ? Theme.opacityLow : 1
        source: Theme.iconForMimeType(item.types[item.kind]) + (item.highlighted ? "?" + Theme.highlightColor : "")
    }
    Column {
        anchors {
            left: icon.right
            leftMargin: Theme.paddingLarge
            right: parent.right
            rightMargin: Theme.horizontalPageMargin
            verticalCenter: parent.verticalCenter
        }

        Label {
            objectName: "name"
            opacity: item.missing ? Theme.opacityHigh : 1
            width: parent.width
            truncationMode: TruncationMode.Fade
            textFormat: Text.PlainText
            text: item.fileName
        }
        Label {
            objectName: "description"
            width: parent.width
            truncationMode: TruncationMode.Fade
            textFormat: Text.PlainText
            font.pixelSize: Theme.fontSizeSmall
            color: item.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
            text: item.describe()
        }
    }
}
