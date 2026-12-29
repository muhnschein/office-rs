// SPDX-License-Identifier: LGPL-2.1-or-later
.pragma library

function dragStart(anchor, selected) {
    return { "anchor": anchor, "target": !selected, "from": anchor, "to": anchor - 1 }
}

function dragTo(drag, index, before) {
    var next = {
        "anchor": drag.anchor,
        "target": drag.target,
        "from": Math.min(drag.anchor, index),
        "to": Math.max(drag.anchor, index)
    }
    var flips = []
    var take = function (first, last) {
        for (var i = first; i <= last; ++i) {
            if (before(i) !== drag.target)
                flips.push(i)
        }
    }
    take(Math.min(drag.from, next.from), Math.max(drag.from, next.from) - 1)
    take(Math.min(drag.to, next.to) + 1, Math.max(drag.to, next.to))
    return { "drag": next, "flips": flips }
}

function autoScroll(y, top, bottom, zone, fastest) {
    if (y < top + zone)
        return -fastest * Math.min(1, (top + zone - y) / zone)
    if (y > bottom - zone)
        return fastest * Math.min(1, (y - bottom + zone) / zone)
    return 0
}
