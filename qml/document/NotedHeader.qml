// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    property alias title: header.title
    property alias description: header.description
    property alias note: line.note

    width: parent ? parent.width : 0
    height: header.height + line.height

    PageHeader {
        id: header
    }
    FileNote {
        id: line

        objectName: "note"
        y: header.height
    }
}
