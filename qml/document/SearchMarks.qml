// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0

Item {
    id: marks

    property Finder finder: Finder { }
    property int page
    property real from
    property real to
    property real zoom
    property Item motion
    property bool shown: true
    readonly property bool found: shown && finder.fresh && finder.count > 0
    readonly property bool here: found && finder.hit.page === page && !finder.hit.inNote

    Areas {
        objectName: "otherHits"
        list: marks.found ? marks.finder.areas(marks.page, marks.from, marks.to) : []
        zoom: marks.zoom
        motion: marks.motion
        color: Theme.rgba(Theme.highlightBackgroundColor, 0.3)
    }
    Areas {
        objectName: "currentHit"
        list: marks.here ? marks.finder.hit.areas : []
        zoom: marks.zoom
        motion: marks.motion
        color: Theme.rgba(Theme.highlightBackgroundColor, 0.6)
    }
}
