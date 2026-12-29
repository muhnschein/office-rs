// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Label {
    property string note

    function words(name) {
        switch (name) {
        case "values-only":
            //% "Only values are shown, without formulas and formatting"
            return qsTrId("office-document-note-values-only")
        case "old-sheet":
            //% "Charts, pictures, comments and conditional formatting of xls files are not shown"
            return qsTrId("office-document-note-old-sheet")
        case "parts-missing":
            //% "Some parts of this file can't be shown"
            return qsTrId("office-document-note-parts-missing")
        case "parts-hidden":
            //% "Comments, footnotes, headers and footers of this file are not shown"
            return qsTrId("office-document-note-parts-hidden")
        default:
            return ""
        }
    }

    x: Theme.horizontalPageMargin
    width: parent ? parent.width - 2 * x : 0
    height: text.length > 0 ? implicitHeight + Theme.paddingLarge : 0
    visible: text.length > 0
    text: words(note)
    wrapMode: Text.Wrap
    font.pixelSize: Theme.fontSizeSmall
    color: Theme.secondaryHighlightColor
}
