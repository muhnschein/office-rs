// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Kirjo 1.0

Item {
    id: queue

    property var paths: []
    property int failed
    property Document current: null
    readonly property bool busy: paths.length > 0

    signal done()

    function start(list) {
        failed = 0
        paths = list
        next()
    }

    function next() {
        var before = current
        current = busy ? file.createObject(queue, { path: paths[0], layoutWidth: 400 }) : null
        if (before)
            before.destroy()
        if (!busy)
            done()
    }

    function end(document, problem) {
        if (document !== current)
            return
        if (problem)
            ++failed
        paths = paths.slice(1)
        next()
    }

    Component {
        id: file

        Document {
            id: document

            onStatusChanged: {
                if (status === "ready" && !saving)
                    save()
                else if (status === "failed")
                    queue.end(document, problem)
            }
            onSaved: queue.end(document, problem)
        }
    }
}
