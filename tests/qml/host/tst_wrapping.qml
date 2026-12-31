// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import QtQuick.Window 2.2
import Alcedo 1.0

Window {
    id: window

    property bool reachedEnd
    property int first

    width: 600
    height: 400
    visible: true

    PageView {
        anchors.fill: parent
        document: doc.number
        revision: doc.revision
        zoom: 2
        onWhole: {
            if (revision !== doc.revision)
                return
            if (window.first === 0) {
                window.first = revision
                doc.layoutWidth = 200
            } else {
                window.reachedEnd = revision > window.first && doc.pageWidth(0) === 200
            }
        }
    }
    Document {
        id: doc

        path: Qt.resolvedUrl("../../documents/letter.docx").toString().replace("file://", "")
        layoutWidth: 300
    }
}
