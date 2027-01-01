// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    property bool sideBySide
    property bool yields
    property real space
    readonly property real fullHeight: beside ? Math.max(header.height, line.height) : header.height + line.height
    readonly property bool folded: yields && space - fullHeight < 3 * Theme.itemSizeExtraSmall
    readonly property bool beside: sideBySide && note.length > 0
    property alias title: header.title
    property alias description: header.description
    property alias leftMargin: header.leftMargin
    property alias topMargin: header.topMargin
    property alias titleHeight: header.titleHeight
    property alias note: line.note

    width: parent ? parent.width : 0
    height: folded ? 0 : fullHeight
    visible: !folded

    PageHeader {
        id: header

        x: beside ? line.x + line.width : 0
        width: parent.width - x
        on_DescriptionLabelChanged: if (_descriptionLabel) _descriptionLabel.textFormat = Text.PlainText
    }
    FileNote {
        id: line

        objectName: "note"
        y: beside ? (parent.height - implicitHeight) / 2 : header.height
        width: beside ? parent.width * 0.6 - x : parent.width - 2 * x
    }
}
