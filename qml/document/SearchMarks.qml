// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

Item {
    id: marks

    property Finder finder: Finder { }
    property int page
    property rect within
    property real zoom
    property Item motion
    property Item paper
    property bool shown: true
    property real lined
    readonly property bool found: shown && finder.fresh && finder.count > 0
    readonly property bool here: found && finder.hit.page === page && !finder.hit.inNote

    HitMarks {
        objectName: "otherHits"
        visible: marks.found
        finder: marks.found ? marks.finder.number : 0
        changes: marks.finder.changes
        page: marks.page
        within: marks.within
        zoom: marks.zoom
        gapAt: marks.motion ? marks.motion.at : 0
        gapHeight: marks.motion ? marks.motion.size : 0
        color: look.light
    }
    HitLook {
        id: look
    }
    Repeater {
        readonly property var list: marks.here && marks.paper ? marks.finder.hit.areas : []

        objectName: "currentHit"
        model: list

        SolidHit {
            place: Qt.rect(modelData.x * marks.zoom, marks.motion.toView(modelData.y * marks.zoom),
                           modelData.width * marks.zoom, modelData.height * marks.zoom)
            paper: marks.paper
            lined: marks.lined
        }
    }
}
