// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Kirjo 1.0

Item {
    id: queue

    property var paths: []
    property var losses: []
    property int failed
    property Document current: null
    readonly property bool busy: paths.length > 0

    signal done()

    function start(list) {
        failed = 0
        losses = []
        paths = list
        next.restart()
    }

    function open() {
        current = file.createObject(queue, { layoutWidth: 400 })
        current.path = paths[0]
    }

    function end(document, problem, lost) {
        if (document !== current)
            return
        if (problem)
            ++failed
        if (lost.length > 0)
            losses = losses.concat({ fileName: paths[0].split("/").pop(), lost: lost })
        current = null
        document.destroy()
        paths = paths.slice(1)
        next.restart()
    }

    Timer {
        id: next

        interval: 0
        onTriggered: {
            if (queue.busy)
                queue.open()
            else
                queue.done()
        }
    }

    Component {
        id: file

        Document {
            id: document

            onStatusChanged: {
                if (status === "ready" && !saving)
                    save()
                else if (status === "failed")
                    queue.end(document, problem, [])
            }
            onSaved: queue.end(document, problem, lost)
        }
    }
}
