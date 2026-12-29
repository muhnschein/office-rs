// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: summary

    property int cells
    property string sum

    width: parent ? parent.width : 0
    height: Theme.itemSizeExtraSmall

    Label {
        id: count

        objectName: "cells"
        x: Theme.horizontalPageMargin
        height: parent.height
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: Theme.fontSizeSmall
        color: Theme.secondaryColor
        //% "%n cells"
        text: qsTrId("office-sheet-cells", summary.cells)
    }
    Row {
        id: total

        objectName: "sum"
        anchors {
            right: parent.right
            rightMargin: Theme.horizontalPageMargin
        }
        height: parent.height
        visible: summary.sum !== ""
        spacing: Theme.paddingSmall

        Label {
            id: sumName

            height: parent.height
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: Theme.fontSizeSmall
            //% "Sum"
            text: qsTrId("office-sheet-sum")
        }
        Label {
            objectName: "sumValue"
            width: Math.min(implicitWidth, summary.width - count.x - count.width - sumName.width
                                           - 2 * total.spacing - 2 * Theme.horizontalPageMargin)
            height: parent.height
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: Theme.fontSizeSmall
            truncationMode: TruncationMode.Fade
            textFormat: Text.PlainText
            color: Theme.highlightColor
            text: summary.sum
        }
    }
}
