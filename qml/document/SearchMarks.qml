// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

Item {
    id: marks

    property Finder finder: Finder { }
    property int page
    property rect within
    property real zoom
    property Item motion
    property Item paper
    property bool shown: true
    readonly property bool found: shown && finder.fresh && finder.count > 0
    readonly property bool here: found && finder.hit.page === page && !finder.hit.inNote

    Areas {
        objectName: "otherHits"
        list: marks.found && marks.finder.at > 0 ? marks.finder.areas(marks.page, marks.within.x, marks.within.y, marks.within.width, marks.within.height) : []
        zoom: marks.zoom
        motion: marks.motion
        color: Theme.rgba(Theme.highlightBackgroundColor, 0.3)
    }
    Repeater {
        readonly property var list: marks.here && marks.paper ? marks.finder.hit.areas : []

        objectName: "currentHit"
        model: list

        SolidHit {
            place: Qt.rect(modelData.x * marks.zoom, marks.motion.toView(modelData.y * marks.zoom),
                           modelData.width * marks.zoom, modelData.height * marks.zoom)
            paper: marks.paper
        }
    }
}
